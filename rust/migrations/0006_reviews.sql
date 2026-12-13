ALTER TABLE observations ADD COLUMN category TEXT CHECK (category IN ('peanut_butter', 'protein_bars'));

CREATE TABLE observation_reviews (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    observation_id UUID NOT NULL UNIQUE,
    trade_item_id UUID NOT NULL,
    action TEXT NOT NULL CHECK (action IN ('accept', 'reject', 'correct')),
    reviewer TEXT NOT NULL CHECK (btrim(reviewer) <> ''),
    reason TEXT NOT NULL CHECK (btrim(reason) <> ''),
    replaces_observation_id UUID UNIQUE,
    decided_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK ((action = 'correct') = (replaces_observation_id IS NOT NULL)),
    CHECK (replaces_observation_id <> observation_id),
    FOREIGN KEY (observation_id, trade_item_id) REFERENCES observations(id, trade_item_id),
    UNIQUE (observation_id, trade_item_id),
    FOREIGN KEY (replaces_observation_id, trade_item_id)
        REFERENCES observation_reviews(observation_id, trade_item_id)
);

CREATE INDEX observation_reviews_by_item ON observation_reviews (trade_item_id, observation_id)
    WHERE action IN ('accept', 'correct');

CREATE TABLE identity_reviews (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    sequence BIGINT GENERATED ALWAYS AS IDENTITY UNIQUE,
    conflict_id UUID NOT NULL REFERENCES identity_conflicts(id),
    action TEXT NOT NULL CHECK (action IN ('dismiss', 'reassign', 'undo')),
    reviewer TEXT NOT NULL CHECK (btrim(reviewer) <> ''),
    reason TEXT NOT NULL CHECK (btrim(reason) <> ''),
    previous_identifier_id UUID REFERENCES identifiers(id),
    next_identifier_id UUID REFERENCES identifiers(id),
    reverses_review_id UUID UNIQUE REFERENCES identity_reviews(id),
    decided_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK ((action = 'undo') = (reverses_review_id IS NOT NULL)),
    CHECK ((action = 'dismiss' AND previous_identifier_id IS NULL AND next_identifier_id IS NULL)
        OR (action <> 'dismiss' AND previous_identifier_id IS NOT NULL
            AND next_identifier_id IS NOT NULL AND previous_identifier_id <> next_identifier_id))
);

CREATE INDEX identity_reviews_by_conflict ON identity_reviews (conflict_id, sequence DESC);

CREATE VIEW open_identity_conflicts AS
SELECT c.*, i.canonical_value, i.trade_item_id AS disputed_item_id
FROM identity_conflicts c
JOIN identifiers i ON i.id = c.identifier_id
LEFT JOIN LATERAL (
    SELECT action FROM identity_reviews r WHERE r.conflict_id = c.id ORDER BY r.sequence DESC LIMIT 1
) latest ON true
WHERE i.namespace = 'gtin' AND i.scope = '' AND (latest.action IS NULL OR latest.action = 'undo');

CREATE TRIGGER observation_reviews_immutable BEFORE UPDATE OR DELETE ON observation_reviews
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
CREATE TRIGGER identity_reviews_immutable BEFORE UPDATE OR DELETE ON identity_reviews
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
