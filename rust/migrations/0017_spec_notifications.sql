CREATE TABLE spec_notifications (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    spec_version_id UUID NOT NULL REFERENCES purchase_spec_versions(id),
    trade_item_id UUID NOT NULL REFERENCES trade_items(id),
    previous_evaluation_id UUID NOT NULL REFERENCES match_evaluations(id),
    evaluation_id UUID REFERENCES match_evaluations(id),
    kind TEXT NOT NULL CHECK (kind IN (
        'match_gained', 'match_lost', 'became_unknown', 'became_mismatch',
        'price_crossed', 'evidence_corrected', 'evidence_retracted'
    )),
    price_crossing TEXT CHECK (price_crossing IN ('within_budget', 'over_budget')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    read_at TIMESTAMPTZ,
    CHECK ((kind = 'evidence_retracted') = (evaluation_id IS NULL)),
    UNIQUE NULLS NOT DISTINCT (spec_version_id, trade_item_id, previous_evaluation_id, evaluation_id)
);
CREATE INDEX spec_notifications_by_version ON spec_notifications (spec_version_id, created_at DESC, id DESC);

CREATE TABLE spec_freshness_schedule (
    spec_version_id UUID NOT NULL REFERENCES purchase_spec_versions(id),
    trade_item_id UUID NOT NULL REFERENCES trade_items(id),
    evaluated_at TIMESTAMPTZ NOT NULL,
    next_run_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (spec_version_id, trade_item_id)
);
CREATE INDEX spec_freshness_due ON spec_freshness_schedule (next_run_at, spec_version_id, trade_item_id);
CREATE INDEX spec_freshness_by_item ON spec_freshness_schedule (trade_item_id);

-- Use the same calculation for migrated history and new evaluations.
CREATE FUNCTION spec_next_run(evaluated_at TIMESTAMPTZ, valid_until TIMESTAMPTZ)
RETURNS TIMESTAMPTZ LANGUAGE SQL IMMUTABLE AS $$
    SELECT LEAST(evaluated_at + interval '24 hours',
                 CASE WHEN valid_until >= evaluated_at THEN valid_until + interval '1 microsecond' END);
$$;

INSERT INTO spec_freshness_schedule (spec_version_id, trade_item_id, evaluated_at, next_run_at)
SELECT DISTINCT ON (e.spec_version_id, m.trade_item_id)
       e.spec_version_id, m.trade_item_id, e.evaluated_at,
       spec_next_run(e.evaluated_at, m.price_valid_until)
FROM match_evaluations e JOIN match_results m ON m.evaluation_id = e.id
JOIN purchase_spec_versions v ON v.id = e.spec_version_id
JOIN purchase_specs s ON s.id = v.spec_id AND s.deleted_at IS NULL
WHERE NOT EXISTS (
    SELECT FROM purchase_spec_versions newer WHERE newer.spec_id = v.spec_id AND newer.revision > v.revision
)
ORDER BY e.spec_version_id, m.trade_item_id, e.evaluated_at DESC, e.id DESC;

ALTER TABLE catalog_outbox DROP CONSTRAINT catalog_outbox_event_type_check,
    ADD CHECK (event_type IN ('version_accepted', 'price_observed', 'spec_revised', 'publication_corrected', 'freshness_due'));
