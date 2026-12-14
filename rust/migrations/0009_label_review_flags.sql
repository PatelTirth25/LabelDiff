CREATE TABLE observation_review_flags (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    observation_id UUID NOT NULL UNIQUE REFERENCES observations(id),
    reviewer TEXT NOT NULL CHECK (btrim(reviewer) <> ''),
    reason TEXT NOT NULL CHECK (btrim(reason) <> ''),
    flagged_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TRIGGER observation_review_flags_immutable BEFORE UPDATE OR DELETE ON observation_review_flags
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
