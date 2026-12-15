"""Exercise match transitions, the freshness clock, and the private inbox."""

import json
import os
import subprocess
from datetime import datetime, timedelta, timezone
from urllib.error import HTTPError
from urllib.parse import urlencode
from urllib.request import ProxyHandler, Request, build_opener

from test_m1 import IMPORTS, ROOT, disposable_api, proposals
from test_m3 import built_web, fixture_gtin
from test_m4_prices import FIXTURES, query, run
from test_m4_saved import SPECS, register
from test_m5_worker import drain, key

INBOX = "/v1/notifications"


def worker_at(database, now):
    subprocess.run(
        ["cargo", "test", "--quiet", "--locked", "--manifest-path", ROOT / "rust" / "Cargo.toml",
         "-p", "labeldiff-api", "worker::tests::postgres_freshness_at", "--", "--ignored", "--exact"],
        env=dict(os.environ, LABELDIFF_FRESHNESS_TEST_DATABASE=database, LABELDIFF_FRESHNESS_TEST_TIME=now.isoformat()),
        check=True, timeout=120,
    )


def exercise(api, database):
    _, owner = register(api)
    _, other = register(api)
    spec = json.loads((FIXTURES / "purchase-spec-v1.json").read_text())
    spec["price_context"].update(location_scope={"scope": "national"}, max_age_days=1)
    saved = api.request(SPECS, headers=owner, body={"submission_key": key(), "spec": spec}, expected=201)
    version = saved["version_id"]
    drain(database)

    api.request(INBOX, expected=401)
    api.request(INBOX, role="reviewer", expected=401)
    api.request(INBOX + "?cursor=invalid", headers=owner, expected=400)
    run_id = key()
    api.request(IMPORTS, role="import", body={"run_id": run_id, "source": "synthetic-inbox",
                                            "source_name": "Synthetic inbox fixture"})
    gtin = fixture_gtin(210)
    original = {**proposals()[0], "gtin": gtin, "source_key": "inbox-label"}

    def label(proposal):
        rows = api.request(f"{IMPORTS}/{run_id}/batches", role="import",
                           body={"batch_id": key(), "proposals": [proposal]})["rows"]
        assert rows[0]["status"] == "recorded"
        return rows[0]["observation_id"]

    observed = label(original)
    api.decide(observed, "accept", "Reviewed synthetic label")
    drain(database)

    def inbox(headers=owner):
        page, response = api.request(INBOX, headers=headers, return_headers=True)
        assert response["Cache-Control"] == "private, no-store"
        return page["items"]

    assert inbox() == []
    template = json.loads((FIXTURES / "price-observation.json").read_text())
    base_time = datetime.now(timezone.utc) - timedelta(minutes=5)

    def price(label, amount, observed_at):
        payload = {**template, "gtin": gtin, "location": {"scope": "national"}, "record_key": label,
                   "observed_at": observed_at.isoformat(), "amount_paise": amount}
        for _ in range(2):
            result = run("record-price", payload, database)
            assert result.returncode == 0, result.stderr
        drain(database)

    price("inbox-low", 15000, base_time)
    first, = inbox()
    assert (first["kind"], first["previous_state"], first["state"]) == ("match_gained", "unknown", "match")
    assert first["observed_on"] == base_time.date().isoformat() and first["read_at"] is None
    assert first["evaluation_id"]
    address = f"{INBOX}/{first['id']}/read"
    assert inbox(other) == []
    api.request(address, headers=other, method="PUT", expected=404)
    api.request(address, headers={"Cookie": owner["Cookie"]}, method="PUT", expected=403)

    observed_at = base_time + timedelta(minutes=1)
    price("inbox-high", 20000, observed_at)
    lost, prior = inbox()
    assert prior == first
    assert (lost["kind"], lost["price_crossing"], lost["state"]) == ("match_lost", "over_budget", "mismatch")
    price("inbox-high-repeat", 20000, observed_at + timedelta(minutes=1))
    assert inbox() == [lost, first]
    observed_at += timedelta(minutes=1)

    corrected = label({**original, "source_revision": "corrected", "ingredients": ["Roasted peanuts", "Sea salt"]})
    api.decide(corrected, "correct", "Correct the synthetic ingredient panel", replaces_observation_id=observed)
    drain(database)
    correction, *history = inbox()
    assert correction["kind"] == "evidence_corrected"
    assert history == [lost, first]

    expiry = observed_at + timedelta(days=1)
    next_run = query(database, f"""
        SELECT to_json(next_run_at) FROM spec_freshness_schedule WHERE spec_version_id = '{version}';
    """)
    assert datetime.fromisoformat(next_run) == expiry + timedelta(microseconds=1)
    worker_at(database, expiry)
    assert inbox() == [correction, lost, first]

    assert query(database, f"""
        UPDATE purchase_specs SET monitoring_enabled = false WHERE id = '{saved["id"]}';
        SELECT count(*) FROM catalog_outbox WHERE event_type = 'freshness_due';
    """) == 0
    worker_at(database, expiry + timedelta(seconds=1))
    assert inbox() == [correction, lost, first]
    assert query(database, f"""
        UPDATE purchase_specs SET monitoring_enabled = true WHERE id = '{saved["id"]}';
        SELECT count(*) FROM catalog_outbox WHERE event_type = 'freshness_due';
    """) == 0
    worker_at(database, expiry + timedelta(seconds=1))
    unknown, *history = inbox()
    assert (unknown["kind"], unknown["state"], unknown["reason"]) == ("became_unknown", "unknown", "stale_sale_price")
    assert unknown["price_crossing"] is None and unknown["observed_on"] == observed_at.date().isoformat()
    assert history == [correction, lost, first]
    drain(database)
    assert len(inbox()) == 4

    with built_web(api) as (origin, _):
        opener = build_opener(ProxyHandler({}))
        path = origin + "/notifications"
        with opener.open(Request(path, headers=owner), timeout=5) as response:
            html = response.read().decode()
            assert response.headers["Cache-Control"] == "private, no-store"
            assert "Match status is now unknown" in html and "Evidence corrected" in html
            assert "The latest sale observation is older than the selected limit." in html
        fields = urlencode({"id": unknown["id"]}).encode()
        form_headers = {**owner, "Accept": "text/html", "Content-Type": "application/x-www-form-urlencoded"}
        try:
            opener.open(Request(path, data=fields, headers={**form_headers, "Origin": "https://example.invalid"}), timeout=5)
            raise AssertionError("cross-origin inbox mutation succeeded")
        except HTTPError as error:
            assert error.code == 403
        with opener.open(Request(path, data=fields, headers={**form_headers, "Origin": origin}), timeout=5) as response:
            assert response.status == 200 and response.geturl() == path
        with opener.open(Request(path, headers=owner), timeout=5) as response:
            assert '>Read<' in response.read().decode()

    read_at = inbox()[0]["read_at"]
    assert read_at is not None
    api.request(f"{INBOX}/{unknown['id']}/read", headers=owner, method="PUT", expected=204)
    assert inbox()[0]["read_at"] == read_at

    # Publication holds also redact older notifications and their evidence links.
    assert query(database, """
        UPDATE sources SET publication_hold_reason = 'Synthetic rights hold' WHERE source_key = 'synthetic-inbox';
        SELECT count(*) FROM spec_notifications;
    """) == 4
    assert all(row["kind"] == "evidence_retracted" and row["evaluation_id"] is None
               and row["observed_on"] is None for row in inbox())


if __name__ == "__main__":
    with disposable_api() as (api, database, _):
        exercise(api, database)
    print("M5 notification fixture passed through T5.06.")
