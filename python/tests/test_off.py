import json
from dataclasses import replace
from pathlib import Path

import duckdb
import pytest

from labeldiff_ingest.off_adapter import RowIssue, map_product, run_dry_run
from labeldiff_ingest.off_snapshot import SnapshotError, SnapshotRef, file_sha256, profile_snapshot
from labeldiff_ingest.proposals import parse_proposal

SOURCE = SnapshotRef("https://example.invalid/synthetic.parquet", "synthetic-1", "2026-12-12T00:00:00Z",
                     "2026-12-13T00:00:00Z", "a" * 64, "synthetic test table")


def product(**fields):
    # Deliberately synthetic labels in the publisher's nested Parquet column shapes.
    raw = {
        "file_row_number": 9,
        "code": "01020304",
        "countries_tags": ["en:india"],
        "categories_tags": ["en:peanut-butters", "en:legume-butters"],
        "product_name": [{"lang": "en", "text": "Secondary fixture name"},
                         {"lang": "main", "text": "Crunchy fixture spread"}],
        "ingredients_text": [{"lang": "main", "text": "Peanuts (roasted, salted), salt"}],
        "nutriments": [{"name": "proteins", "value": 28.5, "100g": 28.5, "serving": 7.0}],
        "images": [{"key": "front_en", "imgid": 1}],
        "brands": "Fixture Brand", "quantity": "350 g", "product_quantity_unit": "g",
        "lang": "en", "last_modified_t": 1797033600, "rev": 7, "nutrition_data_per": "100g",
    }
    return {**raw, **fields}


@pytest.fixture
def snapshot(tmp_path):
    path = tmp_path / "synthetic.parquet"
    rows = [
        product(),
        product(code="001234500014", categories_tags=["en:protein-bars"], quantity="12 oz", ingredients_text=None,
                nutriments=[], images=None),
        product(code="01020305", product_name=[{"lang": "en", "text": " "}]),
        product(code="01020305"),
        product(brands=None, code=None, quantity=None, countries_tags=["en:india", "en:united-kingdom"],
                categories_tags=["en:peanut-butters", "en:protein-bars"]),
        product(countries_tags=["en:india-adjacent"], categories_tags=["en:protein-bars"]),
        product(categories_tags=["en:uncategorized"], brands="Fixture Brand"),
        product(brands=None),
    ]
    with duckdb.connect() as connection:
        connection.execute('''CREATE TABLE fixture (
            code VARCHAR, countries_tags VARCHAR[], categories_tags VARCHAR[],
            product_name STRUCT(lang VARCHAR, text VARCHAR)[],
            ingredients_text STRUCT(lang VARCHAR, text VARCHAR)[],
            nutriments STRUCT(name VARCHAR, value FLOAT, "100g" FLOAT, serving FLOAT)[],
            images STRUCT(key VARCHAR, imgid INTEGER)[],
            brands VARCHAR, quantity VARCHAR, product_quantity_unit VARCHAR,
            lang VARCHAR, last_modified_t BIGINT, rev INTEGER, nutrition_data_per VARCHAR
        )''')
        connection.executemany(
            "INSERT INTO fixture VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [[value for key, value in row.items() if key != "file_row_number"] for row in rows],
        )
        connection.table("fixture").write_parquet(str(path))
    return path, replace(SOURCE, sha256=file_sha256(path))


def test_profile_reports_distinct_scopes_and_missing_data(snapshot):
    path, source = snapshot
    report = profile_snapshot(path, source)
    assert report["schema"]["countries_tags"] == "VARCHAR[]"
    assert report["snapshot"]["rows"] == 8
    assert report["completeness"]["india"] == {
        "rows": 7, "missing_gtin_code": 1, "missing_name": 1,
        "missing_ingredients": 1, "missing_nutrition": 1, "missing_pack_quantity": 1, "missing_image_refs": 1,
    }
    assert report["completeness"]["peanut_butter"]["rows"] == 5
    assert report["completeness"]["protein_bars"]["rows"] == 2
    assert report["completeness"]["category_overlap"]["rows"] == 1
    assert report["india_top_category_tags"][0] == {"tag": "en:peanut-butters", "rows": 5}
    assert report["queries"]["completeness"]


def test_snapshot_hash_and_schema_drift_are_reported(snapshot, tmp_path):
    path, source = snapshot
    with pytest.raises(SnapshotError, match="SHA-256"):
        profile_snapshot(path, SOURCE)
    incomplete = tmp_path / "incomplete.parquet"
    with duckdb.connect() as connection:
        connection.sql("SELECT '01020304' AS code").write_parquet(str(incomplete))
    with pytest.raises(SnapshotError, match="lacks columns: .*countries_tags"):
        profile_snapshot(incomplete, replace(source, sha256=file_sha256(incomplete)))


def test_mapping_matches_golden_and_keeps_label_date_unknown():
    fields = product(nutrients=[{"name": "proteins", "per_100": "28.5"}])
    mapped = map_product(fields, SOURCE)
    expected = Path(__file__).with_name("fixtures") / "off-proposal.json"
    assert mapped == json.loads(expected.read_text())
    assert parse_proposal(json.dumps(mapped)) == mapped
    assert "observed_on" not in mapped and "observed_at" not in mapped
    assert "evidence_refs" not in mapped
    fallback = map_product({**fields, "rev": None}, SOURCE)
    repeated = map_product({**fields, "rev": None, "file_row_number": 10}, replace(SOURCE, sha256="b" * 64))
    assert fallback["source_revision"] == repeated["source_revision"]
    assert fallback["raw_record_ref"] != repeated["raw_record_ref"]


def test_off_internal_code_is_quarantined():
    with pytest.raises(RowIssue) as result:
        map_product(product(code="2000000000001"), SOURCE)
    assert (result.value.code, result.value.status) == ("off_internal_code", "quarantined")


def test_dry_run_reconciles_and_is_byte_stable(snapshot, tmp_path, monkeypatch):
    def validate(_binary, lines):
        return ["invalid_gtin_check_digit" if row["gtin"] == "01020305" else
                "unsupported_unit" if row["quantity_raw"] == "12 oz" else None
                for row in map(json.loads, lines)]

    monkeypatch.setattr("labeldiff_ingest.off_adapter.rust_validation", validate)
    path, source = snapshot
    output = tmp_path / "out"
    report = run_dry_run(path, source, output, Path("unused"), None)
    assert report["counts"] == {"input": 6, "output": 1, "rejected": 2, "quarantined": 3}
    assert report["counts"]["input"] == sum(report["counts"][key] for key in ("output", "rejected", "quarantined"))
    assert report["issues_by_code"]["invalid_gtin_check_digit"] == 1
    assert report["issues_by_code"]["unsupported_unit"] == 1
    first = {file.name: file.read_bytes() for file in output.iterdir()}
    assert run_dry_run(path, source, output, Path("unused"), None) == report
    assert {file.name: file.read_bytes() for file in output.iterdir()} == first
    limited = run_dry_run(path, source, tmp_path / "limited", Path("unused"), 1)
    assert limited["counts"] == {"input": 1, "output": 1, "rejected": 0, "quarantined": 0}
    smoke = run_dry_run(path, source, tmp_path / "smoke", Path("unused"), 100)
    assert smoke["counts"] == {"input": 7, "output": 1, "rejected": 3, "quarantined": 3}
    assert smoke["issues_by_code"]["outside_launch_categories"] == 1
