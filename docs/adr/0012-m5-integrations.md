# 0012 — Assisted drafting, email digest and receipt imports

## Decisions

The signed-in drafting action uses the OpenAI Responses API with a strict schema and no tools. Rust validates field names, operators, types, grounding quotes and explicit numeric units, then constructs a typed PurchaseSpec. Numeric constraints absent from model quotes require clarification. The UI fills editable fields and the existing preview and save actions handle reviewed input. The endpoint persists hourly request counters for eight calls per account and sixty across the service. Timeouts and provider errors fall back to editing. The existing curl dependency supplies bounded HTTPS transport for both providers. Requests and credentials go through standard input and stay out of command arguments and application logs. [OpenAI Structured Outputs](https://developers.openai.com/api/docs/guides/structured-outputs) · [curl configuration](https://curl.se/docs/manpage.html#-K)

Digest opt-in belongs to a consumer account. Each 24-hour window with new notifications creates one ledger entry, and the worker checks current opt-in before delivery. The generic email links to the inbox and to a token-protected unsubscribe form. Settings changes rotate the delivery token. The local log sink records a delivery ID. Resend retries get the same idempotency key within the provider's window. Timeouts and expired in-flight leases become `uncertain` for reconciliation. An opt-out can cancel work that has yet to be handed off to a provider. [Resend idempotency](https://resend.com/docs/dashboard/emails/idempotency-keys)

Price refresh uses a local JSONL import for authorized receipt observations. The rights reference binds to the source key. The importer validates the file before beginning writes. For a validated batch, a source lock serializes attempts, the last successful file hash supports replay, and a failed write rolls back all prices and outbox events for that batch. Source status preserves the last success alongside the latest batch error. Publication, pricing logic and freshness still use the canonical Rust and PostgreSQL paths. [Receipt source register](../source-rights.md#user-supplied-receipt-observations)

## Deferred OCR automation

T5.09 requires measured manual review throughput. The existing benchmark measures extraction accuracy and runtime on synthetic crops and records human review time as unmeasured. Local OCR candidate extraction and manual acceptance remain the supported flow. [OCR benchmark results](../quality-reports/2026-12-14.md#ocr-on-eight-synthetic-crops)
