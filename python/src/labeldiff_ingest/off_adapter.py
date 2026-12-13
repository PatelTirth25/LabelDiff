"""Map OFF source assertions to reviewed-local proposal inputs without a database connection."""

import hashlib
import json
import os
import subprocess
from collections import Counter
from dataclasses import dataclass
from datetime import UTC, datetime
from decimal import Decimal, InvalidOperation
from pathlib import Path
from tempfile import TemporaryDirectory

from jsonschema import ValidationError

from .off_snapshot import CATEGORY_TAGS, COUNTRY_TAG, SOURCE_KEY, SnapshotError, SnapshotRef, file_sha256, open_snapshot
from .proposals import parse_proposal

ADAPTER_SQL = """
SELECT file_row_number, code, categories_tags, product_name, brands, quantity,
       product_quantity_unit, ingredients_text, lang, last_modified_t, rev, nutrition_data_per,
       list_transform(nutriments, n -> struct_pack(name := n.name,
           per_100 := CAST(n."100g" AS VARCHAR), per_serving := CAST(n.serving AS VARCHAR))) AS nutrients
FROM off
WHERE list_contains(countries_tags, $1)
  AND ($4 IS NOT NULL OR list_contains(categories_tags, $2) OR list_contains(categories_tags, $3))
ORDER BY coalesce(list_contains(categories_tags, $2) OR list_contains(categories_tags, $3), false) DESC,
         file_row_number LIMIT $4
""".strip()

CATEGORY_NAMES = {"peanut_butter": "Peanut Butter", "protein_bars": "Protein Bars"}
NUTRIENTS = {
    "proteins": ("protein", "g"),
    "fat": ("fat", "g"),
    "saturated-fat": ("saturated_fat", "g"),
    "carbohydrates": ("carbohydrates", "g"),
    "sugars": ("sugars", "g"),
    "fiber": ("fiber", "g"),
    "salt": ("salt", "g"),
    "sodium": ("sodium", "g"),
    "energy-kcal": ("energy", "kcal"),
    "energy-kj": ("energy", "kj"),
}
REQUIRED_COLUMNS = {"code", "countries_tags", "categories_tags", "product_name", "brands", "quantity",
                    "product_quantity_unit", "ingredients_text", "lang", "last_modified_t", "rev",
                    "nutrition_data_per", "nutriments"}


@dataclass
class RowIssue(Exception):
    code: str
    status: str = "quarantined"


def text(value) -> str | None:
    return (value.strip() or None) if isinstance(value, str) else None


def localized(entries, language) -> str | None:
    translations = {}
    for entry in entries or []:
        if entry and (content := text(entry.get("text"))):
            translations.setdefault(entry.get("lang"), content)
    for preferred in ("main", "en", language):
        if preferred in translations:
            return translations[preferred]
    return next(iter(translations.values()), None)


def required(source: str | None, field: str) -> str:
    if source is None:
        raise RowIssue(f"missing_{field}", "rejected")
    return source


def json_line(value: dict) -> str:
    return json.dumps(value, ensure_ascii=False, allow_nan=False, sort_keys=True, separators=(",", ":"))


def claim_decimal(raw: str) -> str:
    try:
        amount = Decimal(raw)
    except InvalidOperation as error:
        raise RowIssue("invalid_nutrient_value") from error
    if not amount.is_finite() or amount < 0:
        raise RowIssue("invalid_nutrient_value")
    return "0" if amount.is_zero() else format(amount, "f")


def nutrient_claims(row: dict) -> list[dict]:
    basis = row["nutrition_data_per"]
    unit = (row["product_quantity_unit"] or "").lower()
    if basis == "serving":
        field, reference = "per_serving", "per_serving"
    elif basis == "100g" and unit in {"g", "kg"}:
        field, reference = "per_100", "per_100g"
    elif basis in {"100g", "100ml"} and unit in {"ml", "l"}:
        field, reference = "per_100", "per_100ml"
    else:
        return []

    claims = []
    for nutrient in row["nutrients"] or []:
        if nutrient and nutrient.get("name") in NUTRIENTS and nutrient.get(field) is not None:
            code, claim_unit = NUTRIENTS[nutrient["name"]]
            claims.append({"code": code, "value": claim_decimal(nutrient[field]), "unit": claim_unit,
                           "basis": {"preparation": "as_sold", "reference": reference}})
    return claims


def raw_reference(snapshot: SnapshotRef, index: int) -> str:
    return f"off-parquet:{snapshot.sha256}#row={index}"


def map_product(row: dict, snapshot: SnapshotRef) -> dict:
    categories = [key for key, tag in CATEGORY_TAGS.items() if tag in (row["categories_tags"] or [])]
    if not categories:
        raise RowIssue("outside_launch_categories", "rejected")
    if len(categories) != 1:
        raise RowIssue("ambiguous_category")
    category = categories[0]
    brand = required(text(row["brands"]), "brand")
    if "," in brand:
        raise RowIssue("multiple_brands")
    gtin = required(text(row["code"]), "code")
    if not gtin.isascii() or not gtin.isdecimal() or len(gtin) not in {8, 12, 13, 14}:
        raise RowIssue("invalid_gtin_shape")
    if gtin.zfill(14).startswith("0200"):
        # OFF uses EAN-shaped 200 codes for records without a global barcode.
        raise RowIssue("off_internal_code")
    proposal = {
        "schema_version": 1, "source_key": gtin, "retrieved_at": snapshot.retrieved_at,
        "source_kind": "source_assertion", "raw_record_ref": raw_reference(snapshot, row["file_row_number"]),
        "market": "IN", "gtin": gtin, "brand": brand, "family": CATEGORY_NAMES[category],
        "variant": required(localized(row["product_name"], row["lang"]), "product_name"),
        "quantity_raw": required(text(row["quantity"]), "pack_quantity"), "category": category,
    }
    if (ingredients := localized(row["ingredients_text"], row["lang"])) is not None:
        proposal["ingredients"] = [ingredients]
    if claims := nutrient_claims(row):
        proposal["nutrients"] = claims
    if (modified := row["last_modified_t"]) is not None and modified > 0:
        try:
            proposal["source_modified_at"] = datetime.fromtimestamp(modified, UTC).isoformat().replace("+00:00", "Z")
        except (OSError, OverflowError, ValueError) as error:
            raise RowIssue("invalid_source_modified_at") from error
    if (revision := row["rev"]) is not None and revision > 0:
        proposal["source_revision"] = f"rev:{revision}"
    else:
        source = {key: value for key, value in proposal.items() if key not in {"retrieved_at", "raw_record_ref"}}
        proposal["source_revision"] = f"sha256:{hashlib.sha256(json_line(source).encode()).hexdigest()}"
    return proposal


def rust_validation(binary: Path, proposals: list[str]) -> list[str | None]:
    if not proposals:
        return []
    env = {name: os.environ[name] for name in ("PATH", "LD_LIBRARY_PATH", "DYLD_LIBRARY_PATH") if name in os.environ}
    try:
        process = subprocess.run(
            [str(binary.resolve()), "validate-proposals"], input="\n".join(proposals) + "\n",
            capture_output=True, encoding="utf-8", env=env, timeout=30, check=True,
        )
        results = [json.loads(line)["code"] for line in process.stdout.splitlines()]
    except (OSError, subprocess.SubprocessError, KeyError, ValueError) as error:
        raise SnapshotError("Rust proposal validation failed. Build the current labeldiff-api binary.") from error
    if len(results) != len(proposals) or any(code is not None and not isinstance(code, str) for code in results):
        raise SnapshotError("Rust validation returned invalid or incomplete results")
    return results


def run_dry_run(path: Path, snapshot: SnapshotRef, output: Path, validator: Path, limit: int | None) -> dict:
    counts = Counter({"input": 0, "output": 0, "rejected": 0, "quarantined": 0})
    reasons = Counter()
    output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=output.parent, prefix=".off-dry-run-") as staging:
        stage = Path(staging) / "output"
        stage.mkdir(mode=0o700)
        with open_snapshot(path, snapshot, REQUIRED_COLUMNS) as (connection, _):
            result = connection.execute(ADAPTER_SQL, [COUNTRY_TAG, *CATEGORY_TAGS.values(), limit])
            names = [column[0] for column in result.description]
            with (stage / "proposals.jsonl").open("w", encoding="utf-8") as proposals, \
                 (stage / "issues.jsonl").open("w", encoding="utf-8") as issues:
                def issue(ref, problem):
                    counts[problem.status] += 1
                    reasons[problem.code] += 1
                    issues.write(json_line({"raw_record_ref": ref, "status": problem.status, "code": problem.code}) + "\n")

                while raw_rows := result.fetchmany(100):
                    prepared = []
                    for values in raw_rows:
                        row = dict(zip(names, values, strict=True))
                        counts["input"] += 1
                        ref = raw_reference(snapshot, row["file_row_number"])
                        try:
                            line = json_line(map_product(row, snapshot))
                            parse_proposal(line)
                        except RowIssue as problem:
                            issue(ref, problem)
                        except ValidationError:
                            issue(ref, RowIssue("invalid_proposal_schema", "rejected"))
                        else:
                            prepared.append((ref, line))
                    codes = rust_validation(validator, [line for _, line in prepared])
                    for (ref, line), code in zip(prepared, codes, strict=True):
                        if code is None:
                            proposals.write(line + "\n")
                            counts["output"] += 1
                        else:
                            issue(ref, RowIssue(code))

        files = {name: file_sha256(stage / name) for name in ("proposals.jsonl", "issues.jsonl")}
        report = {"source_key": SOURCE_KEY, "snapshot_revision": snapshot.revision, "snapshot_sha256": snapshot.sha256,
                  "retrieved_at": snapshot.retrieved_at, "limit": limit,
                  "selection": "india_sample_launch_first" if limit is not None else "india_launch_categories",
                  "counts": dict(counts),
                  "issues_by_code": dict(reasons), "files_sha256": files}
        (stage / "report.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        try:
            stage.rename(output)
        except OSError:
            if not output.exists():
                raise
            same = output.is_dir() and all((output / item.name).is_file()
                       and file_sha256(output / item.name) == file_sha256(item) for item in stage.iterdir())
            if not same:
                raise SnapshotError("Output already contains different results. Choose a fresh output directory.")
    return report
