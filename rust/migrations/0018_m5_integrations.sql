CREATE TABLE spec_proposal_quota (
    scope TEXT PRIMARY KEY,
    window_start TIMESTAMPTZ NOT NULL,
    used INTEGER NOT NULL CHECK (used > 0)
);

CREATE TABLE digest_settings (
    owner_id UUID PRIMARY KEY REFERENCES consumer_accounts(id),
    email TEXT NOT NULL,
    token UUID NOT NULL UNIQUE DEFAULT gen_random_uuid(),
    enabled BOOLEAN NOT NULL,
    period_start TIMESTAMPTZ NOT NULL,
    next_run_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX digest_settings_due ON digest_settings (next_run_at) WHERE enabled;

CREATE TABLE digest_deliveries (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    owner_id UUID NOT NULL REFERENCES consumer_accounts(id),
    token UUID NOT NULL,
    period_end TIMESTAMPTZ NOT NULL,
    status TEXT NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'sending', 'sent', 'uncertain', 'failed', 'canceled')),
    attempts SMALLINT NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    available_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    first_attempt_at TIMESTAMPTZ,
    lease_until TIMESTAMPTZ,
    UNIQUE (owner_id, token, period_end),
    CHECK ((status = 'sending') = (lease_until IS NOT NULL))
);
CREATE INDEX digest_delivery_work ON digest_deliveries (available_at, id) WHERE status = 'queued';
CREATE INDEX digest_delivery_lease ON digest_deliveries (lease_until) WHERE status = 'sending';

CREATE TABLE receipt_imports (
    source_key TEXT PRIMARY KEY,
    rights_ref TEXT NOT NULL,
    attempted_at TIMESTAMPTZ NOT NULL,
    succeeded_at TIMESTAMPTZ,
    batch_hash BYTEA CHECK (octet_length(batch_hash) = 32),
    last_error TEXT
);
