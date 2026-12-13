CREATE TABLE import_runs (
    id UUID PRIMARY KEY,
    source_id UUID NOT NULL REFERENCES sources(id),
    started_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    finished_at TIMESTAMPTZ
);

CREATE INDEX import_runs_by_source ON import_runs (source_id);

CREATE TABLE import_batches (
    run_id UUID NOT NULL REFERENCES import_runs(id),
    batch_id UUID NOT NULL,
    payload_hash BYTEA NOT NULL CHECK (octet_length(payload_hash) = 32),
    recorded INTEGER NOT NULL CHECK (recorded >= 0),
    duplicate INTEGER NOT NULL CHECK (duplicate >= 0),
    rejected INTEGER NOT NULL CHECK (rejected >= 0),
    quarantined INTEGER NOT NULL CHECK (quarantined >= 0),
    receipt JSONB NOT NULL CHECK (jsonb_typeof(receipt) = 'object'),
    PRIMARY KEY (run_id, batch_id)
);
