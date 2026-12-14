# 0007 — PurchaseSpec rules and price observations

## PurchaseSpec

Schema version 1 accepts one to twelve hard requirements with unique IDs. Both initial categories support declared protein per 100 g, listed added sugar, listed palm oil, and a budget in whole paise per kg. Peanut butter also supports crunchy or smooth texture. A budget rule requires an INR context for the India market with a national, city, or postal-code scope and a maximum observation age of 1 to 30 days. [Typed example](../../contracts/fixtures/purchase-spec-v1.json)

Protein thresholds are exact decimal strings from 0 through 100 g with up to three decimal places. `gte` and `lte` are inclusive. Texture and listed-ingredient rules use `eq`, and the unit-price budget uses `lte`. The price budget range is 1 through 100,000,000 paise per kg. Rust rejects extra fields and operators outside the schema.

Ingredient taxonomy version 1 uses exact alias entries after normalizing case and whitespace. For example, jaggery counts as a listed added sugar and palm olein counts as palm oil. A named ingredient can establish its presence in a reviewed partial panel. An absence claim requires a complete reviewed declaration with recognized entries. Generic oil, unspecified syrup, and unfamiliar compound entries leave the result unknown. The rules describe the label evidence. [FSSAI food categories](https://fcstraining.fssai.gov.in/standard-product) · [Codex named vegetable oils](https://www.fao.org/4/Y2774E/y2774e04.htm)

The pure evaluator returns a state, reason, observed value where known, and provenance for each requirement. It uses reviewed label claims for hard matches and preserves source assertions as a reason for uncertainty. Protein uses the as-sold, per-100-g declaration in grams. Each version is evaluated independently with AND semantics. An item receives a confirmed match or mismatch when all plausible versions agree on that outcome. Budget rules use the contextual unit-price evaluator. [Preview and pricing decisions](0008-purchase-spec-preview.md)

## Price capture

`record-price` accepts a bounded JSON observation on stdin in local or test mode. The source kind identifies synthetic, authorized-receipt, or permitted-source evidence. Opaque source and record keys preserve traceability while keeping receipt contents and personal details out of the price model. The source record key is unique within the price source. The same normalized payload returns the original row and a changed payload for the same key fails. [Synthetic example](../../contracts/fixtures/price-observation.json)

A retailer listing is scoped to the retailer and market. Prices also carry national, city, or postal-code scope, an observed instant, INR paise, and a price kind. Sale prices record availability and can carry membership, coupon, minimum pack count, or minimum spend conditions. MRP rows record the printed amount. The sale-price view returns sale observations and preserves their availability and promotion fields for T4.04.

Rust resolves a submitted GTIN through the published identity mapping and checks any supplied pack quantity against the exact trade item. A missing mapping, disputed barcode, conflicting listing identifier, or incompatible pack leaves the observation unattached. The sale-price view also checks for newer conflicting listing evidence and rechecks that the GTIN still maps to the original trade item. An identity decision can withdraw a prior observation from the view while its original mapping and data remain available for audit.

## Consequences

Migration 0014 adds retailer listings, identifier claims, and append-only observations to the existing PostgreSQL database. The fixture uses synthetic observations on disposable PostgreSQL. T4.04 uses the stored context to evaluate offer eligibility, freshness, and unit price.
