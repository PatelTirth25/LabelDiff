"""Read and profile an identified Open Food Facts Parquet export locally."""

import hashlib
import json
import re
from contextlib import contextmanager
from dataclasses import asdict, dataclass
from pathlib import Path

import duckdb
from rfc3339_validator import validate_rfc3339

SOURCE_KEY = "open_food_facts"
COUNTRY_TAG = "en:india"
CATEGORY_TAGS = {"peanut_butter": "en:peanut-butters", "protein_bars": "en:protein-bars"}

PROFILE_SQL = """
WITH india AS MATERIALIZED (
    SELECT coalesce(list_contains(categories_tags, $2), false) AS peanut_butter,
           coalesce(list_contains(categories_tags, $3), false) AS protein_bars,
           nullif(trim(code), '') IS NOT NULL AS has_code,
           coalesce(len(list_filter(product_name, x -> nullif(trim(x.text), '') IS NOT NULL)), 0) > 0 AS has_name,
           coalesce(len(list_filter(ingredients_text, x -> nullif(trim(x.text), '') IS NOT NULL)), 0) > 0 AS has_ingredients,
           coalesce(len(list_filter(nutriments, x -> coalesce(isfinite(x.value), false)
                       OR coalesce(isfinite(x."100g"), false) OR coalesce(isfinite(x.serving), false))), 0) > 0 AS has_nutrition,
           nullif(trim(quantity), '') IS NOT NULL AS has_pack_quantity,
           coalesce(len(list_filter(images, x -> x.imgid > 0 OR nullif(trim(x.key), '') IS NOT NULL)), 0) > 0 AS has_image_refs
    FROM off WHERE list_contains(countries_tags, $1)
), scopes AS (SELECT unnest(['india', 'peanut_butter', 'protein_bars', 'category_overlap']) AS scope)
SELECT scope, count(has_code) AS rows,
       count_if(NOT has_code)::BIGINT AS missing_gtin_code,
       count_if(NOT has_name)::BIGINT AS missing_name,
       count_if(NOT has_ingredients)::BIGINT AS missing_ingredients,
       count_if(NOT has_nutrition)::BIGINT AS missing_nutrition,
       count_if(NOT has_pack_quantity)::BIGINT AS missing_pack_quantity,
       count_if(NOT has_image_refs)::BIGINT AS missing_image_refs
FROM scopes LEFT JOIN india ON scope = 'india'
    OR (scope = 'peanut_butter' AND peanut_butter)
    OR (scope = 'protein_bars' AND protein_bars)
    OR (scope = 'category_overlap' AND peanut_butter AND protein_bars)
GROUP BY scope ORDER BY scope
""".strip()

TAXONOMY_SQL = """
SELECT tag, count(*) AS rows
FROM (
    SELECT unnest(list_distinct(categories_tags)) AS tag
    FROM off WHERE list_contains(countries_tags, $1)
) tags
GROUP BY tag ORDER BY rows DESC, tag LIMIT 20
""".strip()


class SnapshotError(ValueError):
    """A snapshot or its provenance does not meet the input contract."""


@dataclass(frozen=True)
class SnapshotRef:
    url: str
    revision: str
    published_at: str
    retrieved_at: str
    sha256: str
    scope: str

    @classmethod
    def read(cls, path: Path) -> "SnapshotRef":
        try:
            snapshot = cls(**json.loads(path.read_text(encoding="utf-8")))
        except (TypeError, json.JSONDecodeError) as error:
            raise SnapshotError("Invalid Open Food Facts snapshot manifest") from error
        if any(not isinstance(value, str) or not value.strip() for value in asdict(snapshot).values()):
            raise SnapshotError("Snapshot manifest fields must be nonempty strings")
        if not snapshot.url.startswith("https://") or not re.fullmatch(r"[a-f0-9]{64}", snapshot.sha256):
            raise SnapshotError("Snapshot manifest requires an HTTPS URL and lowercase SHA-256")
        if not all(validate_rfc3339(value) for value in (snapshot.published_at, snapshot.retrieved_at)):
            raise SnapshotError("Snapshot dates must be RFC 3339 timestamps with an offset")
        return snapshot


def file_sha256(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


@contextmanager
def open_snapshot(path: Path, snapshot: SnapshotRef, columns: set[str]):
    if not path.is_file():
        raise SnapshotError("Provide a local Open Food Facts Parquet file")
    if file_sha256(path) != snapshot.sha256:
        raise SnapshotError("Local Parquet SHA-256 differs from the snapshot manifest")

    with duckdb.connect() as connection:
        connection.read_parquet(str(path.resolve()), file_row_number=True).create_view("off")
        schema = {
            row[0]: row[1] for row in connection.execute("DESCRIBE off").fetchall()
        }
        missing = columns.difference(schema)
        if missing:
            raise SnapshotError(f"Parquet snapshot lacks columns: {', '.join(sorted(missing))}")
        yield connection, schema


def profile_snapshot(path: Path, snapshot: SnapshotRef) -> dict:
    required = {"code", "countries_tags", "categories_tags", "product_name", "ingredients_text",
                "nutriments", "quantity", "images"}
    with open_snapshot(path, snapshot, required) as (connection, schema):
        file_rows = connection.execute("SELECT count(*) FROM off").fetchone()[0]
        rows = connection.execute(PROFILE_SQL, [COUNTRY_TAG, *CATEGORY_TAGS.values()])
        names = [column[0] for column in rows.description]
        scopes = {row[0]: dict(zip(names[1:], (value or 0 for value in row[1:]), strict=True)) for row in rows.fetchall()}
        taxonomy = [
            {"tag": tag, "rows": count}
            for tag, count in connection.execute(TAXONOMY_SQL, [COUNTRY_TAG]).fetchall()
        ]
    return {
        "source_key": SOURCE_KEY,
        "snapshot": {**asdict(snapshot), "bytes": path.stat().st_size, "rows": file_rows},
        "duckdb_version": duckdb.__version__,
        "schema": {column: column_type for column, column_type in schema.items() if column != "file_row_number"},
        "scope_filters": {"country_tag": COUNTRY_TAG, "category_tags": CATEGORY_TAGS},
        "completeness": scopes,
        "india_top_category_tags": taxonomy,
        "queries": {"completeness": PROFILE_SQL, "taxonomy": TAXONOMY_SQL},
    }
