# Open Food Facts snapshot profile

## Snapshot identity

The parent is the [official food Parquet export at revision `f819424`](https://huggingface.co/datasets/openfoodfacts/product-database/blob/f8194242117b5fced464112006add3e611a1cd7b/food.parquet), published on 2026-12-12 at 11:36:04 UTC. The publisher reports 7,852,360,917 bytes and SHA-256 `adab3710159247ee62f20518d8db1e85f70803eb8cef9b603926edec78bb8fcf` for the parent.

The measured Parquet projects **1,388,917 rows from 1,392 complete parent row groups**. Its seven zero-based ranges are listed below. Byte-range retrieval supplied the complete rows and the publisher's Parquet metadata. The selected file is 199,472,208 bytes and has SHA-256 `6b42b4c339531b18d65b0a3c130417c106fd065a67bbac5c848d9cc85f95feda`. The [manifest](off-snapshot.manifest.json) records the acquisition timestamp and checksum used by both commands. All counts describe this selection.

| Scope | Rows | Missing code | Missing name | Missing ingredients | Missing nutrition | Missing quantity | Missing image refs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `en:india` | 1,131 | 0 | 156 | 589 | 376 | 482 | 108 |
| India and `en:peanut-butters` | 12 | 0 | 0 | 5 | 1 | 2 | 0 |
| India and `en:protein-bars` | 2 | 0 | 0 | 0 | 0 | 0 | 0 |
| India with both launch tags | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

DuckDB found `VARCHAR[]` country and category tags, a `VARCHAR` product code and quantity, localized name and ingredient structs, nested nutrition values, and image-reference structs. The profiler counts a nonblank text or code as present, checks for a finite nutrition value, and checks for an image ID or reference key. The top India tags included `en:plant-based-foods-and-beverages` (256), `en:plant-based-foods` (219), and `en:snacks` (191). A row can carry several taxonomy tags. The JSON report contains the schema and exact profiling queries.

## Reproduce the profile and dry run

Run from the repository root in `nix develop`. The selected file is stored in the ignored directory below. To reconstruct it from the parent export, use the selection recipe in the next section.

```sh
snapshot=data/downloads/openfoodfacts/f8194242117b5fced464112006add3e611a1cd7b/food-selected.parquet
manifest=docs/off-snapshot.manifest.json
reports=data/reports/openfoodfacts/f8194242
mkdir -p "$reports"

cargo build --locked --manifest-path rust/Cargo.toml --package labeldiff-api --target-dir rust/target
uv run --locked --project python python -m labeldiff_ingest.off profile "$snapshot" \
  --manifest "$manifest" > "$reports/profile.json"
uv run --locked --project python python -m labeldiff_ingest.off dry-run "$snapshot" \
  --manifest "$manifest" --output "$reports/dry-run-india-100"
uv run --locked --project python python -m labeldiff_ingest.off dry-run "$snapshot" \
  --manifest "$manifest" --output "$reports/dry-run-launch" --all
```

The initial 100-row run takes India-tagged rows with launch-category rows first and records other categories as outside scope. `--all` selects the launch categories only. The adapter uses the named brand, localized product text, declared pack, source revision or content hash, and a reference to the source Parquet row. It preserves the ingredient declaration as one string, maps supported nutrient values with an explicit basis, and leaves the observation date unknown. The Python schema validates the wire shape and the Rust validator checks GTIN checksums, quantities, and other domain rules. OFF-assigned internal codes and conflicting category or brand claims go to the issues file for review.

| Dry run | Input | Proposals | Rejected | Quarantined |
| --- | ---: | ---: | ---: | ---: |
| 100-row India sample | 100 | 11 | 87 | 2 |
| Full launch-category selection | 14 | 11 | 1 | 2 |

The sample included 86 rows outside the launch categories. Both runs rejected one row with missing pack quantity and quarantined two rows listing multiple brands. A repeat of the 100-row run reproduced the proposal, issue, and report files byte-for-byte.

## Re-create the selected Parquet from its parent

Put the verified parent export at `food.parquet` beside the selected file path above. Run the following with the locked Python tooling. The command uses DuckDB 1.5.6, retains the original row number, and projects image IDs and keys for completeness. Keep these Parquet files under `data/`.

```sh
export snapshot
uv run --locked --project python python - <<'PY'
import os
from pathlib import Path

import duckdb

from labeldiff_ingest.off_snapshot import file_sha256

selected = Path(os.environ["snapshot"])
parent = selected.with_name("food.parquet")
assert file_sha256(parent) == "adab3710159247ee62f20518d8db1e85f70803eb8cef9b603926edec78bb8fcf"
ranges = [(0, 306188), (307174, 439738), (566221, 736085), (871996, 1078128),
          (1214650, 1370617), (1554627, 1743743), (1934945, 2164031)]
predicate = " OR ".join(f"(file_row_number >= {lo} AND file_row_number < {hi})" for lo, hi in ranges)
with duckdb.connect(config={"threads": "1"}) as connection:
    query = """SELECT file_row_number AS publisher_row_number, code, countries_tags, categories_tags, product_name,
        ingredients_text, nutriments, list_transform(images, x -> struct_pack(key := x.key, imgid := x.imgid)) AS images,
        brands, quantity, product_quantity_unit, lang, last_modified_t, rev, nutrition_data_per
        FROM read_parquet(?, file_row_number = true) WHERE """ + predicate + " ORDER BY file_row_number"
    connection.sql(query, params=[str(parent)]).write_parquet(str(selected), compression="zstd")
assert file_sha256(selected) == "6b42b4c339531b18d65b0a3c130417c106fd065a67bbac5c848d9cc85f95feda"
PY
```
