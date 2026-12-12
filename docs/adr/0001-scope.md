# 0001 — Initial project scope

## Context

Packaged food labels can vary by market, pack size and date. The initial catalog needs to distinguish imported claims from reviewed label evidence so people can trace comparisons and buying-rule results back to a source.

## Decision

Build LabelDiff as an India-first, local-first project, starting with peanut butter and protein bars. Keep PurchaseSpec in LabelDiff so requirement matching uses the same product identities, accepted label versions and evidence. Rust owns canonical data and matching, Python submits ingestion and extraction proposals, and SvelteKit presents results through the Rust API.

The first end-to-end slice uses a synthetic fixture to import a product, resolve its barcode, accept a label version, find it through search, evaluate three rules and show the evidence. Persist only claims that pass the appropriate review as accepted label facts. Represent missing evidence as unknown in matching results.

## Alternatives considered

- A broad catalog at launch would spread data collection and label review across more categories before the process is proven.
- A separate PurchaseSpec service would require a shared identity and evidence contract before the matching rules stabilize.
- Starting with retailer feeds or AI extraction would make the first slice depend on source access or model output. Synthetic fixtures let us verify the product and review flow first.

## Consequences

Early coverage is limited to the two categories. Later integrations, including retailer feeds, OCR and automated monitoring, depend on a working core and suitable source permissions. Checkout, automatic purchases, medical and allergy-safety guarantees, and unauthorized retailer scraping are outside MVP scope.
