"""Verify local PurchaseSpec validation and price capture on a disposable catalog."""

import json
import os
import subprocess
import uuid
from concurrent.futures import ThreadPoolExecutor

from test_m1 import IMPORTS, LARGE_GTIN, PRODUCTS, ROOT, SMALL_GTIN, disposable_api, exercise, proposals

BINARY = ROOT / "rust" / "target" / "debug" / "labeldiff-api"
FIXTURES = ROOT / "contracts" / "fixtures"


def run(command, payload, database, *, app_env="test"):
    return subprocess.run([BINARY, command], text=True, input=json.dumps(payload), capture_output=True,
                          env=dict(os.environ, APP_ENV=app_env, DATABASE_URL=database), timeout=10)


def query(database, sql):
    result = subprocess.run(["psql", "-XqAt", "-v", "ON_ERROR_STOP=1", database],
                            input=sql, text=True, check=True, capture_output=True, timeout=10)
    return json.loads(result.stdout)


def exercise_prices(api, database):
    small = api.request(f"{PRODUCTS}/by-gtin/{SMALL_GTIN}")["id"]
    large = api.request(f"{PRODUCTS}/by-gtin/{LARGE_GTIN}")["id"]
    fixture = json.loads((FIXTURES / "price-observation.json").read_text())
    spec = json.loads((FIXTURES / "purchase-spec-v1.json").read_text())
    validated = run("validate-spec", spec, database)
    assert validated.returncode == 0, validated.stderr
    assert json.loads(validated.stdout)["price_context"]["location_scope"]["city"] == "bengaluru"
    bad_spec = {**spec, "requirements": [{"id": "r1", "field": "arbitrary", "op": "eq", "value": True}]}
    assert run("validate-spec", bad_spec, database).returncode == 1

    def record(**overrides):
        result = run("record-price", fixture | overrides, database)
        assert result.returncode == 0, result.stderr
        return json.loads(result.stdout)

    def sale_keys():
        return query(database, """
            SELECT coalesce(json_agg(source_record_key ORDER BY source_record_key), '[]'::json)
            FROM mapped_sale_prices;
        """)

    assert run("record-price", fixture, database, app_env="production").returncode == 1
    for changes in (
        {"currency": "USD"}, {"market": "US"}, {"amount_paise": 0}, {"amount_paise": 120.5},
        {"gtin": "01020305"}, {"location": {"scope": "postal_code", "code": "012345"}},
        {"kind": "mrp"}, {"promotions": [{"kind": "minimum_quantity", "packs": 1}]},
        {"promotions": [{"kind": "execute", "value": "true"}]},
        {"observed_at": "2026-12-14T09:00:00.000000001Z"},
    ):
        response = run("record-price", fixture | changes, database)
        assert response.returncode == 1, changes
    assert sale_keys() == []

    first = record()
    assert first["trade_item_id"] == small and first["mapping_state"] == "exact" and not first["replayed"]
    assert record(location={"scope": "city", "state": "ka", "city": "  Bengaluru "}) == {**first, "replayed": True}
    assert run("record-price", fixture | {"amount_paise": 17501}, database).returncode == 1

    city = record(record_key="price-02", location={"scope": "city", "state": "MH", "city": "Mumbai"},
                  amount_paise=19200)
    assert city["listing_id"] == first["listing_id"]
    retailer = record(record_key="price-03", retailer_key="other-fixture-retailer",
                      amount_paise=18300, source_kind="permitted_source")
    assert retailer["listing_id"] != first["listing_id"] and retailer["trade_item_id"] == small
    record(record_key="price-04", kind="mrp", availability=None, amount_paise=21500)
    promoted = record(record_key="price-05", availability="unavailable", amount_paise=15900,
                      observed_at="2026-12-14T15:00:00+05:30",
                      promotions=[{"kind": "member_only"}, {"kind": "minimum_quantity", "packs": 2}])
    assert promoted["listing_id"] == first["listing_id"]
    rows = query(database, """
        SELECT json_agg(json_build_array(retailer_key, location_key, amount_paise, currency,
                                       price_kind, availability, promotions, extract(epoch FROM observed_at))
                        ORDER BY source_record_key)
        FROM price_observations
        JOIN retailer_listings ON retailer_listings.id = price_observations.listing_id
        JOIN retailers ON retailers.id = retailer_listings.retailer_id;
    """)
    assert [row[:3] for row in rows] == [
        ["fixture-retailer", "KA:bengaluru", 17500], ["fixture-retailer", "MH:mumbai", 19200],
        ["other-fixture-retailer", "KA:bengaluru", 18300], ["fixture-retailer", "KA:bengaluru", 21500],
        ["fixture-retailer", "KA:bengaluru", 15900],
    ]
    assert rows[3][3:7] == ["INR", "mrp", None, []]
    assert rows[4][3:7] == ["INR", "sale", "unavailable", [
        {"kind": "member_only"}, {"kind": "minimum_quantity", "packs": 2},
    ]]
    assert rows[4][7] - rows[0][7] == 1800
    assert sale_keys() == ["price-01", "price-02", "price-03", "price-05"]

    no_gtin = record(record_key="no-gtin", gtin=None)
    unknown = record(record_key="unknown", listing_key="unknown-pack", gtin="0000000000017")
    assert all(row["mapping_state"] == "unresolved" and row["trade_item_id"] is None for row in (no_gtin, unknown))
    listing = {"listing_key": "reused-listing"}
    assert record(record_key="previous-sale", **listing)["mapping_state"] == "exact"
    ambiguous = record(record_key="competing-sale", gtin=LARGE_GTIN, net_quantity=None, **listing)
    assert ambiguous["mapping_state"] == "ambiguous" and ambiguous["trade_item_id"] is None
    size_listing = {"listing_key": "inconsistent-size"}
    assert record(record_key="pack-earlier", **size_listing)["mapping_state"] == "exact"
    mismatch = record(record_key="wrong-pack", **size_listing, net_quantity={
        "count": 1, "each": {"amount": "1", "unit": "kg"},
    })
    assert mismatch["mapping_state"] == "incompatible_pack" and mismatch["trade_item_id"] is None
    assert record(record_key="pack-later", **size_listing)["mapping_state"] == "ambiguous"
    assert sale_keys() == ["price-01", "price-02", "price-03", "price-05"]

    with ThreadPoolExecutor(max_workers=2) as workers:
        receipts = list(workers.map(lambda _: record(record_key="parallel"), range(2)))
    assert receipts[0]["id"] == receipts[1]["id"]
    assert {receipt["replayed"] for receipt in receipts} == {True, False}

    run_id = str(uuid.uuid4())
    api.request(IMPORTS, role="import", body={
        "run_id": run_id, "source": "synthetic-m4-conflict", "source_name": "Synthetic mapping conflict",
    })
    conflict = api.request(f"{IMPORTS}/{run_id}/batches", role="import", body={
        "batch_id": str(uuid.uuid4()), "proposals": [proposals()[-1]],
    })["rows"][0]["conflict_id"]
    assert record(record_key="disputed", listing_key="disputed")["mapping_state"] == "ambiguous"
    assert sale_keys() == []
    api.decide(conflict, "reassign", "Synthetic identity reassignment", target_trade_item_id=large)
    assert api.request(f"{PRODUCTS}/by-gtin/{SMALL_GTIN}")["id"] == large
    assert sale_keys() == []
    new = record(record_key="after-reassignment", listing_key="new-listing", net_quantity={
        "count": 1, "each": {"amount": "1", "unit": "kg"},
    })
    assert new["trade_item_id"] == large and sale_keys() == ["after-reassignment"]


def main():
    with disposable_api() as (api, database, evidence_dir):
        exercise(api, database, evidence_dir)
        exercise_prices(api, database)
    print("M4 fixture passed for typed specs, contextual price history, idempotent writes, and listing safety.")


if __name__ == "__main__":
    main()
