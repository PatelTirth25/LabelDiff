CREATE TABLE observations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    sequence BIGINT GENERATED ALWAYS AS IDENTITY UNIQUE,
    trade_item_id UUID NOT NULL REFERENCES trade_items(id),
    source_id UUID NOT NULL REFERENCES sources(id),
    source_record_key TEXT NOT NULL CHECK (octet_length(source_record_key) BETWEEN 1 AND 512),
    revision_key TEXT NOT NULL CHECK (octet_length(revision_key) BETWEEN 1 AND 512),
    raw_record_ref TEXT NOT NULL CHECK (btrim(raw_record_ref) <> ''),
    source_kind TEXT NOT NULL CHECK (source_kind IN ('source_assertion', 'label_transcription')),
    observed_on DATE,
    observed_at TIMESTAMPTZ,
    CHECK (observed_on IS NULL OR observed_at IS NULL),
    source_modified_at TIMESTAMPTZ,
    retrieved_at TIMESTAMPTZ NOT NULL,
    ingested_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (source_id, source_record_key, revision_key),
    UNIQUE (id, trade_item_id)
);

CREATE INDEX observations_by_stream ON observations
    (trade_item_id, source_id, source_record_key, sequence DESC);

CREATE TABLE evidence_assets (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    observation_id UUID NOT NULL REFERENCES observations(id),
    asset_ref TEXT NOT NULL CHECK (btrim(asset_ref) <> ''),
    media_type TEXT NOT NULL CHECK (btrim(media_type) <> ''),
    rights TEXT NOT NULL CHECK (btrim(rights) <> ''),
    UNIQUE (observation_id, asset_ref)
);

CREATE TABLE field_claims (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    observation_id UUID NOT NULL,
    trade_item_id UUID NOT NULL,
    field TEXT NOT NULL CHECK (octet_length(field) BETWEEN 1 AND 512),
    raw_value JSONB NOT NULL CHECK (jsonb_typeof(raw_value) <> 'null'),
    FOREIGN KEY (observation_id, trade_item_id) REFERENCES observations(id, trade_item_id),
    UNIQUE (observation_id, field),
    UNIQUE (id, trade_item_id)
);

CREATE FUNCTION reject_evidence_mutation() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'recorded evidence is immutable' USING ERRCODE = '55000';
END;
$$;

CREATE TRIGGER observations_immutable BEFORE UPDATE OR DELETE ON observations
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
CREATE TRIGGER evidence_assets_immutable BEFORE UPDATE OR DELETE ON evidence_assets
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
CREATE TRIGGER field_claims_immutable BEFORE UPDATE OR DELETE ON field_claims
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
