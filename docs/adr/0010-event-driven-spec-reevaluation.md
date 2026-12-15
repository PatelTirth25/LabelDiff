# 0010 — Event-driven spec reevaluation

## Decisions

Write outbox entries from PostgreSQL insert triggers on canonical label reviews, identity reviews, price observations, and spec revisions. An entry contains the type and canonical IDs. Canonical write and event share one transaction. Replaying an existing review, observation, or spec submission leaves the existing event in place. Migration 0016 begins capture for new writes.

Run the Rust worker as a separate process using the existing database. Each worker processes one job at a time. It locks a batch of up to 32 undispatched events, creates one dispatch job per event, and marks those events dispatched in the same statement. Workers use `FOR UPDATE SKIP LOCKED` to claim jobs independently. A 30-second lease and fresh token identify each attempt. Failures retry after one, two, four, and eight seconds. A fifth failure or an expired fifth lease leaves the job in the database with status `dead` and an error code. A job that loses its lease cannot commit results or children. [PostgreSQL SELECT locking clauses](https://www.postgresql.org/docs/17/sql-select.html#SQL-FOR-UPDATE-SHARE)

A dispatch job looks up current publication and selects active specs for the affected items' categories. A price event targets budget specs within the affected market and location scopes. It includes previously mapped items when a new observation can supersede a sale or make its listing ambiguous. A spec revision event targets the products in that revision's category. The worker queues the exact revision and item, then reuses the preview matcher against the current reviewed catalog. Fan-out uses a set-based insert per event. Results are saved under an internal job key in the same transaction that completes the job. The completion path locks the saved spec and checks its current revision again. Deleted, paused, or superseded work completes without a new result.

## Consequences

The worker needs PostgreSQL and the existing application binary. The watchlist can show incremental outcomes for items beyond the manual evaluation page. Direct links open the saved incremental result, and the default saved-spec page retains the manual list. Capture starts with new writes after the migration. Match transitions, notifications, and time-driven freshness are later tasks.
