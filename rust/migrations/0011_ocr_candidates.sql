CREATE TABLE observation_ocr_candidates (
    observation_id UUID NOT NULL REFERENCES observations(id),
    ordinal INTEGER NOT NULL CHECK (ordinal BETWEEN 0 AND 63),
    image_id UUID NOT NULL REFERENCES observation_images(id),
    candidate JSONB NOT NULL CHECK (jsonb_typeof(candidate) = 'object'),
    PRIMARY KEY (observation_id, ordinal)
);

CREATE TRIGGER observation_ocr_candidates_immutable BEFORE UPDATE OR DELETE ON observation_ocr_candidates
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
