"""Evaluate a reviewed synthetic sample and verify privacy and release boundaries."""

import json
import os
from collections import Counter
from datetime import datetime, timezone
from urllib.error import HTTPError
from urllib.parse import urlencode
from urllib.request import ProxyHandler, Request, build_opener
from unittest.mock import patch

from test_m1 import IMPORTS, LABELS, PRODUCTS, REVIEW, disposable_api, fixture_png, proposals
from test_m3 import built_web, fixture_gtin
from test_m4_preview import PREVIEW, seed
from test_m4_prices import FIXTURES, query, run
from test_m4_saved import SPECS, WATCH, register
from test_m5_worker import drain, key

CONSUMER = {"X-LabelDiff-Consumer": "1"}
ACCOUNT = "/v1/consumer/account"
LOGIN = "/v1/consumer/session"


def benchmark(api, fixture):
    valid_spec = json.loads((FIXTURES / "purchase-spec-v1.json").read_text())
    valid_spec["price_context"]["location_scope"] = {"scope": "national"}
    indexed = {
        entry["product"]["family"]: entry for entry in api.request(PREVIEW, body={"spec": valid_spec, "limit": 16})["candidates"]
    }
    expected = {
        "Exact budget": ("match", None),
        "One paise above": ("mismatch", None),
        "Stale offer": ("unknown", "stale_sale_price"),
        "Conditional sale": ("unknown", "conditional_offer"),
        "Unavailable offer": ("unknown", "offer_unavailable"),
        "Incomplete panel": ("unknown", "incomplete_ingredient_panel"),
        "Imported claim": ("unknown", "source_assertion"),
        "Competing label": ("unknown", "competing_versions"),
        "Many labels": ("unknown", "label_limit_exceeded"),
        "Many offers": ("unknown", "offer_limit_exceeded"),
        "Latest unknown": ("unknown", "missing_sale_price"),
    }
    outcomes = Counter()
    unknown = Counter()
    for title, (state, reason) in expected.items():
        actual = indexed[title]["evaluation"]
        assert actual["state"] == state, (title, actual["state"])
        outcomes[state] += 1
        if reason:
            observed_reasons = {rule["reason"] for version in actual["versions"] for rule in version["rules"]}
            assert reason in observed_reasons or reason == actual["reason"], (title, reason)
            unknown[reason] += 1
    bar_spec = {**valid_spec, "category": "protein_bars", "requirements": valid_spec["requirements"][1:2]}
    bar, = api.request(PREVIEW, body={"spec": bar_spec})["candidates"]
    assert bar["evaluation"]["state"] == "match"
    outcomes["match"] += 1

    exact, _, _, version = fixture
    title = indexed["Exact budget"]["product"]
    saved = api.request(f"{PRODUCTS}/{exact['Exact budget']}/versions/{version}")["snapshot"]["claims"]
    checks = {
        "weight": title["each_amount"] == "350" and title["each_unit"] == "g",
        "count": title["pack_count"] == 1,
        "ingredients": saved["ingredients"] == ["Roasted peanuts", "Salt"],
        "gtin": fixture_gtin(100).zfill(14) in title["gtins"],
        "protein": indexed["Exact budget"]["evaluation"]["versions"][0]["rules"][1]["observed"] == "28",
        "bar_protein": bar["evaluation"]["versions"][0]["rules"][0]["observed"] == "28",
    }
    assert all(checks.values()), checks
    print(json.dumps({"synthetic_records": len(expected) + 1, "fields_checked": len(checks),
                      "field_errors": 0, "confirmed_matches": outcomes["match"], "false_positive_matches": 0,
                      "outcomes": dict(outcomes), "primary_unknowns": dict(unknown)}))
    return valid_spec


def source_holds(api, database, spec, fixture):
    items, exact_price, _, _ = fixture
    run_id = key()
    api.request(IMPORTS, role="import", body={"run_id": run_id, "source": "consumer_contribution",
                                            "source_name": "Reserved source"}, expected=400)
    api.request(IMPORTS, role="import", body={"run_id": run_id, "source": "unregistered-fixture",
                                            "source_name": "Unregistered fixture"})
    gtin = fixture_gtin(251)
    existing_gtin = fixture_gtin(100)
    rows = [
        {**proposals()[0], "source_key": "held-label", "gtin": gtin, "family": "Held fixture"},
        {**proposals()[0], "source_key": "held-conflict", "gtin": existing_gtin, "quantity_raw": "1 kg"},
    ]
    first, conflict = api.request(f"{IMPORTS}/{run_id}/batches", role="import",
                                  body={"batch_id": key(), "proposals": rows})["rows"]
    assert first["status"] == "recorded" and conflict["status"] == "quarantined"
    observed = first["observation_id"]
    assert api.decide(observed, "accept", "Check rights", expected=409)["code"] == "source_rights_pending"
    api.request(f"{PRODUCTS}/by-gtin/{gtin}", expected=404)
    assert api.request(f"{PRODUCTS}/by-gtin/{existing_gtin}")["id"] == items["Exact budget"]

    sample = json.loads((FIXTURES / "price-observation.json").read_text())
    response = run("record-price", {**sample, "source_kind": "permitted_source",
                   "record_key": "rights-held-sale", "location": {"scope": "national"},
                   "listing_key": "price-0", "gtin": existing_gtin, "amount_paise": 1,
                   "observed_at": datetime.now(timezone.utc).isoformat()}, database)
    assert response.returncode == 0, response.stderr
    visible = api.request(PREVIEW, body={"spec": spec, "limit": 16})["candidates"]
    exact = next(item for item in visible if item["product"]["id"] == items["Exact budget"])
    assert exact["evaluation"]["versions"][0]["rules"][4]["price"]["observation_id"] == exact_price


def deletion(api, database, spec, fixture):
    credential, owner = register(api)
    _, other = register(api)
    payload = {"account_key": credential}
    cookie = api.request(LOGIN, method="POST", headers=CONSUMER, body=payload, expected=204)
    second_session = {**CONSUMER, "Cookie": cookie["Set-Cookie"].split(";", 1)[0]}
    item = fixture[0]["Exact budget"]
    saved = api.request(SPECS, body={"submission_key": key(), "spec": spec}, headers=owner, expected=201)
    api.request(f"{SPECS}/{saved['id']}", method="PATCH", headers=owner, expected=200,
                body={"submission_key": key(), "base_version_id": saved["version_id"], "spec": {**spec, "name": "Private revised spec"}})
    api.request(f"{WATCH}/{item}", method="PUT", headers=owner, expected=204)
    api.request("/v1/notifications/digest", method="PUT", headers=owner, expected=204,
                body={"enabled": True, "email": "erase.fixture@example.test"})
    body = {"submission_key": key(), "item_id": item, "ingredients": ["Roasted peanuts", "Fixture spice"],
            "notes": "Synthetic private fixture note", "consent": True}
    submission = api.request("/v1/contributions", headers=owner, body=body, expected=201)["id"]
    upload = f"/v1/contributions/{submission}/images/panels/ingredients"
    image = api.request(upload, method="PUT", headers={**owner, "Content-Type": "image/png"},
                        body=fixture_png(), expected=200)["id"]
    reviewer_path = f"{LABELS}/{submission}"
    api.request(reviewer_path + f"/images/{image}", role="reviewer")
    public_version = api.request(reviewer_path, role="reviewer")["version_id"]
    api.decide(submission, "accept", "Reviewed fixture")
    public_path = f"{PRODUCTS}/{item}/versions/{public_version}"
    api.request(public_path)
    drain(database)

    api.request(ACCOUNT, method="DELETE", headers=CONSUMER, expected=401)
    api.request(ACCOUNT, method="DELETE", headers={"Cookie": owner["Cookie"]}, expected=403)
    api.request(f"{SPECS}/{saved['id']}", headers=other, expected=404)
    api.request(f"/v1/contributions/{submission}/images/{image}", headers=other, expected=404)
    api.request(ACCOUNT, method="DELETE", headers=owner, expected=204)
    api.request(LOGIN, body=payload, headers=CONSUMER, expected=401)
    for old in (owner, second_session):
        api.request(WATCH, headers=old, expected=401)
        api.request(SPECS, headers=old, expected=401)
    assert api.request(WATCH, headers=other)["items"] == []
    api.request(public_path, expected=404)
    api.request(reviewer_path, role="reviewer", expected=404)
    api.request(reviewer_path + f"/images/{image}", role="reviewer", expected=404)
    assert not any(row["id"] == submission for row in api.request(REVIEW, role="reviewer")["tasks"])
    assert query(database, f"""
        SELECT json_build_array((SELECT count(*) FROM consumer_accounts WHERE key_hash IS NULL AND deleted_at IS NOT NULL),
                 (SELECT count(*) FROM purchase_specs), (SELECT count(*) FROM match_results),
                 (SELECT count(*) FROM digest_settings), (SELECT count(*) FROM watchlist_items),
                 (SELECT count(*) FROM contributions WHERE observation_id = '{submission}' AND owner_id IS NULL AND notes IS NULL),
                 (SELECT count(*) FROM contribution_images));
    """) == [1, 0, 0, 0, 0, 1, 0]
    drain(database)
    return [credential, owner["Cookie"].split("=", 1)[1], other["Cookie"].split("=", 1)[1]]


def security(api, database):
    login = {"account_key": "0" * 64}
    api.request(LOGIN, headers=CONSUMER, body=login, expected=401)
    assert query(database, """
        UPDATE consumer_auth_limits SET attempts = 60, time_bucket = date_trunc('minute', statement_timestamp())
        WHERE action = 'login';
        SELECT attempts FROM consumer_auth_limits WHERE action = 'login';
    """) == 60
    api.request(LOGIN, headers=CONSUMER, body=login, expected=429)
    with built_web(api, app_env="production") as (origin, _):
        opener = build_opener(ProxyHandler({}))
        with opener.open(origin + "/search", timeout=8) as response:
            assert "Reviewer sign-in" not in response.read().decode()
        for path in ("/admin", "/admin/login", f"/admin/labels/{key()}"):
            try:
                opener.open(Request(origin + path, headers={"Accept": "text/html"}), timeout=8)
            except HTTPError as error:
                assert error.code == 404
            else:
                raise AssertionError("public reviewer route was available")
    with built_web(api) as (origin, _):
        opener = build_opener(ProxyHandler({}))
        with opener.open(origin + "/admin/login", timeout=8) as response:
            assert response.status == 200
        _, owner = register(api)
        with opener.open(Request(origin + "/watchlist", headers=owner), timeout=8) as response:
            assert "Delete my account" in response.read().decode()
        confirm = urlencode({"intent": "erase"}).encode()
        try:
            opener.open(Request(origin + "/watchlist", data=confirm, headers={**owner, "Origin": origin,
                                "Accept": "text/html", "Content-Type": "application/x-www-form-urlencoded"}), timeout=8)
        except HTTPError as error:
            assert error.code == 400
        else:
            raise AssertionError("deletion was accepted without explicit confirmation")
        assert api.request(WATCH, headers=owner)["items"] == []


if __name__ == "__main__":
    with patch.dict(os.environ, APP_ENV="test", NOTIFICATION_MODE="log"), disposable_api(rust_log="trace") as (api, database, evidence):
        fixture = seed(api, database)
        spec = benchmark(api, fixture)
        source_holds(api, database, spec, fixture)
        secret_markers = deletion(api, database, spec, fixture)
        security(api, database)
        log = (evidence.parent / "api.log").read_text()
        for private in [*secret_markers, api.tokens["import"], api.tokens["reviewer"], database, "Synthetic private fixture note",
                        "erase.fixture@example.test"]:
            assert private not in log
    print("M6 quality, privacy, and defensive security fixture passed.")
