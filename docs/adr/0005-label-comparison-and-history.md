# 0005 — Label comparison and history

## Context

Label versions can coexist, and a reviewer can correct a transcription of an earlier observation. Consumers need to compare specific reviewed labels and see which changes are supported by the catalog evidence.

## Decision

`POST /v1/compare` accepts two to four distinct item and version pairs from the published catalog. Rust verifies each pair and reads the matching snapshots in a single read-only transaction. SvelteKit keeps the exact selections and optional shopper-entered INR pack prices in the URL. Prices apply to the selected pack and are used for the calculation in that request.

Align nutrient rows by nutrient, normalized unit, preparation, and reference. Convert nutritional kcal to kJ using the exact factor 4.184, preferring the printed kJ value when the label declares both units. Keep a separate row for each basis. [NIST Guide to the SI](https://www.nist.gov/system/files/documents/2017/05/09/fs376-b.pdf#page=19)

Calculate protein per pack from declared as-sold protein per 100 g or per 100 mL and the total pack quantity of the same dimension. Divide the entered price by that amount and round half up to a paise. Missing inputs, incompatible bases or quantities outside the decimal range leave the affected metric unknown. A declaration of zero protein gives zero grams per pack and leaves cost per gram undefined.

`GET /v1/products/{id}/label-diff` compares two distinct reviewed snapshots on the same published item. Reuse the domain's material diff for pack quantity, ordered ingredients and nutrient declarations. Use audited correction links and coexisting versions to describe the relationship. First-observed dates come from the earliest publishable dated observation of each version, grouped by India calendar date. An undated observation remains undated. History is scoped to one trade item and does not infer a successor from another GTIN.

## Consequences

Comparison and history use existing reviewed observations and publication rules and require no new infrastructure or database migration. Serving-only and as-prepared declarations remain visible on their own rows. The history page acknowledges gaps in the observed record and treats dates as evidence of observation, with reformulation dates unknown. The separate price observation model is scheduled for a later milestone.
