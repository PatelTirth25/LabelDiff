# 0011 — Spec notifications and freshness

## Decisions

Compare the new worker result with the latest saved result for the same revision and product. An initial evaluation establishes a baseline. Changes distinguish match, mismatch, and unknown. Price crossings require known prices on both sides of the same budget rule across the evaluated labels. A publication correction can produce a notice even when the outcome stays the same. Each evaluation pair yields at most one notice, with the price crossing recorded alongside an outcome change when both apply. A withdrawal can be recorded without a new evaluation.

Save the transition with the evaluation and lease completion. The saved-spec lock serializes writers and the evaluation timestamp prevents an older snapshot from emitting a later transition. The new table uses stable evaluation references and the existing consumer session and ownership checks. The inbox reads current publication rights before returning links, states, and dates. Marking an entry read keeps the original read timestamp.

Persist a UTC freshness deadline for each evaluated product and spec revision, including the latest stored results from before migration 0017. The next deadline is the earlier of the selected price's expiry and a 24-hour evidence check. If the evaluation no longer relies on fresh price evidence, schedule another check after 24 hours. The worker locks up to 32 eligible schedule rows at a time, creates jobs and advances the deadlines in one operation. Current revisions with monitoring enabled are eligible. A pause retains the next deadline so work can resume when monitoring is enabled. Existing retry and lease behavior applies to scheduled jobs. [PostgreSQL row locking](https://www.postgresql.org/docs/17/sql-select.html#SQL-FOR-UPDATE-SHARE)

## Consequences

The existing Rust worker processes both event-driven checks and freshness checks. Price freshness reflects observed evidence and may become unknown when that evidence expires. The inbox requires a consumer account and uses `/v1/notifications` with an owner-scoped read action. Immutable evaluations remain available by exact revision where publication rights allow.
