"""Exercise PurchaseSpec preview through the API and built consumer web app."""

import argparse
import json
import os
import subprocess
import uuid
from datetime import datetime, timedelta, timezone
from urllib.parse import urlencode
from urllib.request import ProxyHandler, Request, build_opener

from test_m1 import IMPORTS, PRODUCTS, REVIEW, ROOT, disposable_api, proposals
from test_m3 import built_web, fixture_gtin
from test_m4_prices import FIXTURES, run

PREVIEW = "/v1/specs/preview"


def seed(api, database):
    run_id = str(uuid.uuid4())
    api.request(IMPORTS, role="import", body={"run_id": run_id, "source": "synthetic-preview", "source_name": "Published preview fixture"})
    titles = ["Exact budget", "One paise above", "Stale offer", "Conditional sale", "Unavailable offer",
              "Incomplete panel", "Imported claim", "Competing label", "Many labels", "Many offers",
              "Latest unknown", "Fixture bar", "Pending label"]
    base = proposals()[0]
    rows = [
        {**base, "source_key": f"preview-{index}", "gtin": fixture_gtin(100 + index), "family": title,
         "source_kind": "source_assertion" if title == "Imported claim" else "label_transcription",
         "category": "protein_bars" if title == "Fixture bar" else "peanut_butter"}
        for index, title in enumerate(titles)
    ]
    path = f"{IMPORTS}/{run_id}/batches"
    receipt = api.request(path, role="import", body={"batch_id": str(uuid.uuid4()), "proposals": rows})["rows"]
    assert all(row["status"] == "recorded" for row in receipt)
    item_ids = {task["id"]: task["details"]["trade_item_id"]
                for task in api.request(REVIEW, role="reviewer")["tasks"]}
    items = {}
    for title, row in zip(titles[:-1], receipt[:-1], strict=True):
        if title == "Incomplete panel":
            api.decide(row["observation_id"], "flag_partial", "Incomplete synthetic ingredient panel")
        api.decide(row["observation_id"], "accept", "Reviewed synthetic panel")
        items[title] = item_ids[row["observation_id"]]
    alternatives = [
        {**rows[7], "source_revision": "coexisting-preview", "nutrients": [{**base["nutrients"][0], "value": "20"}]},
        *[{**rows[8], "source_revision": f"extra-{number}", "nutrients": [
            {**base["nutrients"][0], "value": str(number)}
        ]} for number in range(8)],
    ]
    for other in api.request(path, role="import", body={"batch_id": str(uuid.uuid4()), "proposals": alternatives})["rows"]:
        api.decide(other["observation_id"], "accept", "Coexisting synthetic label")

    fresh = datetime.now(timezone.utc) - timedelta(minutes=30)
    template = json.loads((FIXTURES / "price-observation.json").read_text())

    def add(index, key, **overrides):
        record = run("record-price", {
            **template, "listing_key": f"price-{index}", "gtin": rows[index]["gtin"],
            "location": {"scope": "national"}, "record_key": key, "observed_at": fresh.isoformat(), **overrides,
        }, database)
        assert record.returncode == 0, record.stderr
        return json.loads(record.stdout)

    exact = add(0, "exact")
    add(0, "printed-mrp", kind="mrp", availability=None, amount_paise=10000)
    add(1, "one-paise-above", amount_paise=17501)
    add(2, "stale", observed_at=(fresh - timedelta(days=8)).isoformat())
    add(3, "member", promotions=[{"kind": "member_only"}])
    add(4, "earlier-available", observed_at=(fresh - timedelta(hours=1)).isoformat())
    add(4, "out-of-stock", availability="unavailable")
    add(5, "incomplete-price")
    add(6, "imported-price")
    add(7, "coexisting-price")
    for index in range(17):
        add(9, f"too-many-{index}", listing_key=f"offer-limit-{index}")
    add(10, "older-mapped", observed_at=(fresh - timedelta(hours=1)).isoformat())
    add(10, "newer-unmapped", gtin=None)
    return items, exact["id"], item_ids[receipt[-1]["observation_id"]], receipt[0]["version_id"]


def exercise_api(api, fixture):
    items, exact_id, unpublished, version_id = fixture
    spec = json.loads((FIXTURES / "purchase-spec-v1.json").read_text())
    spec["price_context"]["location_scope"] = {"scope": "national"}
    payload = {"spec": spec, "limit": 16}
    page, headers = api.request(PREVIEW, body=payload, return_headers=True)
    assert headers["Cache-Control"] == "private, no-store"
    assert page["next_cursor"] is None
    indexed = {candidate["product"]["family"]: candidate for candidate in page["candidates"]}
    assert unpublished not in {candidate["product"]["id"] for candidate in indexed.values()}
    assert indexed.keys() == items.keys() - {"Fixture bar"}
    exact = indexed["Exact budget"]["evaluation"]
    assert exact["state"] == "match"
    assert exact["versions"][0]["version_id"] == version_id
    assert all(rule["state"] == "match" for rule in exact["versions"][0]["rules"])
    price = exact["versions"][0]["rules"][4]["price"]
    assert (price["observation_id"], price["pack_price_paise"], price["unit_price_paise"]) == (exact_id, 17500, "50000")
    assert price["age_seconds"] >= 1800 and price["location"] == {"scope": "national"}
    assert "source_record_key" not in json.dumps(page) and "raw_record_ref" not in json.dumps(page)

    def evaluate(title, state, reason, index=4):
        evaluation = indexed[title]["evaluation"]
        assert evaluation["state"] == state, (title, evaluation)
        rule = evaluation["versions"][0]["rules"][index]
        assert rule["reason"] == reason, (title, rule)

    evaluate("One paise above", "mismatch", "above_maximum")
    evaluate("Stale offer", "unknown", "stale_sale_price")
    evaluate("Conditional sale", "unknown", "conditional_offer")
    evaluate("Unavailable offer", "unknown", "offer_unavailable")
    evaluate("Latest unknown", "unknown", "missing_sale_price")
    evaluate("Many offers", "unknown", "offer_limit_exceeded")
    evaluate("Imported claim", "unknown", "source_assertion", index=1)
    evaluate("Incomplete panel", "unknown", "incomplete_ingredient_panel", index=2)
    assert indexed["Competing label"]["evaluation"]["reason"] == "competing_versions"
    assert indexed["Many labels"]["evaluation"]["reason"] == "label_limit_exceeded"
    assert indexed["Many labels"]["evaluation"]["versions"] == []

    seen = []
    cursor = None
    for _ in range(4):
        chunk = api.request(PREVIEW, body={"spec": spec, "limit": 3, "cursor": cursor})
        assert len(chunk["candidates"]) <= 3
        seen.extend(candidate["product"]["id"] for candidate in chunk["candidates"])
        cursor = chunk["next_cursor"]
        if not cursor:
            break
    assert not cursor and len(seen) == len(set(seen)) == len(indexed)
    for invalid in (0, 17, -1):
        api.request(PREVIEW, body={"spec": spec, "limit": invalid}, expected=400)
    api.request(PREVIEW, body={**payload, "cursor": "invalid"}, expected=400)
    api.request(PREVIEW, body={**payload, "spec": {**spec, "requirements": [{"id": "r", "field": "custom", "op": "eval", "value": "1"}]}},
                expected=400)
    api.request(PREVIEW, method="POST", body=b"x" * 8193, headers={"Content-Type": "application/json"}, expected=413)
    api.request(PREVIEW, method="POST", body=b"{}", headers={"Content-Type": "text/plain"}, expected=415)
    alternate_context = {**spec["price_context"], "location_scope": {"scope": "postal_code", "code": "560001"}}
    wrong_location = api.request(PREVIEW, body={**payload, "spec": {**spec, "price_context": alternate_context}})
    exact_other = next(row["evaluation"] for row in wrong_location["candidates"] if row["product"]["id"] == items["Exact budget"])
    assert exact_other["versions"][0]["rules"][4]["reason"] == "missing_sale_price"
    bars = api.request(PREVIEW, body={"spec": {**spec, "category": "protein_bars", "requirements": spec["requirements"][1:2]}})
    assert [candidate["product"]["id"] for candidate in bars["candidates"]] == [items["Fixture bar"]]
    assert api.request(f"{PRODUCTS}/{items['Exact budget']}")["id"] == items["Exact budget"]


def exercise_web(origin):
    opener = build_opener(ProxyHandler({}))
    URL = f"{origin}/specs"
    with opener.open(URL, timeout=10) as response:
        assert "Preview a PurchaseSpec" in response.read().decode()
    encoded = urlencode({"category": "peanut_butter", "protein": "25", "budget": "500", "scope": "national"}).encode()
    headers = {"Origin": origin, "Content-Type": "application/x-www-form-urlencoded"}
    request = Request(URL, data=encoded, headers={**headers, "Accept": "text/html"})
    with opener.open(request, timeout=10) as response:
        assert "no-store" in response.headers.get("Cache-Control", ""), response.headers
        page = response.read().decode()
    for text in ("Exact budget", "₹500.00/kg", "Above the limit", "The latest sale observation is older",
                 "requires a promotion", "Price recorded for this trade item"):
        assert text in page, text
    request_json = Request(URL, data=encoded, headers={**headers, "Accept": "application/json"})
    with opener.open(request_json, timeout=10) as response:
        assert "no-store" in response.headers.get("Cache-Control", ""), response.headers
        assert json.load(response)["type"] == "success"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--playwright", action="store_true")
    options = parser.parse_args()
    with disposable_api() as (api, database, _):
        fixture = seed(api, database)
        exercise_api(api, fixture)
        with built_web(api) as (origin, temporary):
            exercise_web(origin)
            if options.playwright:
                args = ["pnpm", "--dir", "web", "exec", "playwright", "test", "src/e2e/spec-preview.spec.ts",
                        "--workers=1", f"--output={temporary}/playwright-results"]
                subprocess.run(args, cwd=ROOT, env=dict(os.environ, LABELDIFF_PREVIEW_ORIGIN=origin), check=True)
    print("PurchaseSpec preview passed for bounded candidates, reviewed evidence and typed web controls.")


if __name__ == "__main__":
    main()
