-- These snapshots record proposed label contents. Review decisions are separate records.
CREATE TABLE label_versions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trade_item_id UUID NOT NULL REFERENCES trade_items(id),
    schema_version INTEGER NOT NULL CHECK (schema_version > 0),
    fingerprint BYTEA NOT NULL CHECK (octet_length(fingerprint) = 32),
    snapshot JSONB NOT NULL CHECK (jsonb_typeof(snapshot) = 'object'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (trade_item_id, schema_version, fingerprint),
    UNIQUE (id, trade_item_id)
);

CREATE TABLE observation_versions (
    observation_id UUID PRIMARY KEY,
    label_version_id UUID NOT NULL,
    trade_item_id UUID NOT NULL,
    FOREIGN KEY (observation_id, trade_item_id) REFERENCES observations(id, trade_item_id),
    FOREIGN KEY (label_version_id, trade_item_id) REFERENCES label_versions(id, trade_item_id),
    UNIQUE (observation_id, trade_item_id)
);

CREATE INDEX observation_versions_by_version ON observation_versions (label_version_id);

CREATE TABLE version_claim_links (
    observation_id UUID NOT NULL,
    claim_id UUID NOT NULL,
    trade_item_id UUID NOT NULL,
    FOREIGN KEY (observation_id, trade_item_id) REFERENCES observation_versions(observation_id, trade_item_id),
    FOREIGN KEY (claim_id, trade_item_id) REFERENCES field_claims(id, trade_item_id),
    PRIMARY KEY (observation_id, claim_id)
);

CREATE INDEX version_claim_links_by_claim ON version_claim_links (claim_id);

CREATE TRIGGER label_versions_immutable BEFORE UPDATE OR DELETE ON label_versions
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
CREATE TRIGGER observation_versions_immutable BEFORE UPDATE OR DELETE ON observation_versions
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
CREATE TRIGGER version_claim_links_immutable BEFORE UPDATE OR DELETE ON version_claim_links
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
