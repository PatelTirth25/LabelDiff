# 0008 — Unit prices and PurchaseSpec preview

## Decisions

Price evaluation uses the exact reviewed net pack weight and the shopper’s chosen location and maximum observation age. Location matching is exact for the selected national, city, or PIN code scope. A later sale observation in the same listing and location supersedes an older one. Future observations fall outside the evaluation instant. The price rule uses fresh, available sales with no recorded promotion conditions. If several qualify, Rust selects the lowest pack price and reports its retailer, location, age, observation ID and amount. The offer applies to the trade item. Each plausible physical label version is evaluated separately.

The budget comparison multiplies integer paise by 1,000 and compares it with the exact budget times the gram amount. An equal value meets the budget. The response rounds whole paise per kg for display after deciding the outcome. Missing quantity, volume units, stale prices, unavailable listings, and conditional offers have distinct explanations.

`POST /v1/specs/preview` validates the typed spec and evaluates a page of published items in one read-only PostgreSQL transaction. The cursor is scoped to the category. It pages the catalog independently of the match outcome and batches reviewed field provenance and recent listing observations for the entire page. The public response includes review-linked claims and offer identifiers. Source record references, receipt material, and reviewer notes stay private.

The API defaults to eight candidates and accepts up to sixteen per page. The label evaluation is limited to eight active versions per item, and the price evaluation to sixteen current listings per item and location. Exceeding either relevant limit produces an explicit unknown result. The editor uses twelve candidates per page. The generated API contract shares the Rust rule types used by validation and evaluation.

## Consequences

The form at `/specs` submits typed rules through SvelteKit and renders the Rust explanations. Browser code formats fields and results for display. The preview API is read-only and uses reviewed claims and migration 0014. The authenticated save action uses the same evaluator. [Saved spec design](0009-saved-specifications-and-watchlists.md)
