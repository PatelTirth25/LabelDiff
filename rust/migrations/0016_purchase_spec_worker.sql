CREATE TABLE catalog_outbox (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    event_type TEXT NOT NULL CHECK (event_type IN (
        'version_accepted', 'price_observed', 'spec_revised', 'publication_corrected'
    )),
    source_id UUID NOT NULL,
    item_ids UUID[] NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    dispatched_at TIMESTAMPTZ,
    UNIQUE (event_type, source_id)
);
CREATE INDEX pending_catalog_outbox ON catalog_outbox (id) WHERE dispatched_at IS NULL;

-- The event contains canonical IDs only. The worker reads current publication
-- and pricing views rather than copying evidence or private specs into the queue.
CREATE FUNCTION record_catalog_event() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    CASE TG_TABLE_NAME
        WHEN 'observation_reviews' THEN
            IF NEW.action IN ('accept', 'correct') THEN
                INSERT INTO catalog_outbox (event_type, source_id, item_ids)
                VALUES (CASE NEW.action WHEN 'accept' THEN 'version_accepted'
                        ELSE 'publication_corrected' END, NEW.id, ARRAY[NEW.trade_item_id]);
            END IF;
        WHEN 'identity_reviews' THEN
            INSERT INTO catalog_outbox (event_type, source_id, item_ids)
            SELECT 'publication_corrected', NEW.id, array_agg(DISTINCT i.trade_item_id)
            FROM identity_conflicts c JOIN identifiers i
              ON i.id IN (c.identifier_id, NEW.previous_identifier_id, NEW.next_identifier_id)
            WHERE c.id = NEW.conflict_id;
        WHEN 'price_observations' THEN
            INSERT INTO catalog_outbox (event_type, source_id) VALUES ('price_observed', NEW.id);
        WHEN 'purchase_spec_versions' THEN
            INSERT INTO catalog_outbox (event_type, source_id) VALUES ('spec_revised', NEW.id);
    END CASE;
    RETURN NEW;
END;
$$;

CREATE TRIGGER label_review_outbox AFTER INSERT ON observation_reviews
    FOR EACH ROW EXECUTE FUNCTION record_catalog_event();
CREATE TRIGGER identity_review_outbox AFTER INSERT ON identity_reviews
    FOR EACH ROW EXECUTE FUNCTION record_catalog_event();
CREATE TRIGGER price_observation_outbox AFTER INSERT ON price_observations
    FOR EACH ROW EXECUTE FUNCTION record_catalog_event();
CREATE TRIGGER spec_revision_outbox AFTER INSERT ON purchase_spec_versions
    FOR EACH ROW EXECUTE FUNCTION record_catalog_event();

CREATE TABLE reevaluation_jobs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    event_id BIGINT NOT NULL REFERENCES catalog_outbox(id),
    spec_version_id UUID REFERENCES purchase_spec_versions(id),
    item_id UUID REFERENCES trade_items(id),
    status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'running', 'succeeded', 'dead')),
    available_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    attempts SMALLINT NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    lease_token UUID,
    lease_until TIMESTAMPTZ,
    last_error TEXT,
    CHECK ((spec_version_id IS NULL) = (item_id IS NULL)),
    CHECK ((status = 'running' AND num_nonnulls(lease_token, lease_until) = 2)
        OR (status <> 'running' AND num_nonnulls(lease_token, lease_until) = 0)),
    UNIQUE NULLS NOT DISTINCT (event_id, spec_version_id, item_id)
);
CREATE INDEX queued_reevaluations ON reevaluation_jobs (available_at, id) WHERE status = 'queued';
CREATE INDEX leased_reevaluations ON reevaluation_jobs (lease_until, id) WHERE status = 'running';
CREATE INDEX spec_versions_by_category ON purchase_spec_versions ((specification ->> 'category'));

-- A private job key and a user-supplied submission key occupy separate namespaces.
ALTER TABLE match_evaluations
    ADD COLUMN kind TEXT NOT NULL DEFAULT 'manual' CHECK (kind IN ('manual', 'incremental')),
    DROP CONSTRAINT match_evaluations_spec_version_id_submission_key_key,
    ADD UNIQUE (spec_version_id, kind, submission_key);
