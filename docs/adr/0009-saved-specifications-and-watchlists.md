# 0009 — Saved specifications and watchlists

## Decisions

Reuse the local consumer account and eight-hour session for contributions, saved specifications, and watchlists. The web session cookie covers the three account areas. SvelteKit forwards only that cookie, checks the origin of write forms, and marks private responses as non-cacheable. Axum requires the consumer session and a custom header for writes. Queries constrain records to the account from the session. [OWASP CSRF guidance](https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html)

Saving creates a specification and its first immutable revision. Editing uses the current revision ID and appends a version under a PostgreSQL row lock. A stale edit returns a conflict. The same submission key and payload replay the original save. Deletion sets a tombstone and clears monitoring eligibility, preserving the audit history. [PostgreSQL row locks](https://www.postgresql.org/docs/17/explicit-locking.html)

Save, revise, and **Evaluate again** reuse the catalog preview evaluator for the first twelve candidates. Rust reads the catalog in a repeatable-read snapshot and stores the calculation time, immutable spec revision, ruleset version, reviewed label and claim provenance, and price observation references. PostgreSQL commits each new revision and its initial evaluation together. A retry returns the original evaluation. The result views check current publication rights before returning saved evidence.

The watchlist stores trade item IDs per account. It shows the latest visible saved result for a watched product across the current revisions of the account’s specs. A result keeps the outcome observed at evaluation time. Once a price it depended on expires, the page marks the price evidence as stale. A product outside the saved evaluation page has a visible empty state. Older revision results are accessible from their revision links.

## Consequences

Migration 0015 adds private ownership, revision, evaluation, and watchlist tables. Account keys and session lifetime follow the existing local consumer flow. Evaluations run when the owner saves, revises, or requests another evaluation. The stored revision and evidence IDs remain available for follow-up work on scheduled evaluations.
