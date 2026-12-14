CREATE TABLE observation_images (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    observation_id UUID NOT NULL REFERENCES observations(id),
    panel TEXT NOT NULL CHECK (panel IN ('front', 'gtin', 'ingredients', 'nutrition', 'pack_details')),
    checksum BYTEA NOT NULL CHECK (octet_length(checksum) = 32),
    reviewer TEXT NOT NULL CHECK (btrim(reviewer) <> ''),
    uploaded_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (observation_id, panel, checksum)
);

CREATE TABLE image_publication_reviews (
    sequence BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    image_id UUID NOT NULL REFERENCES observation_images(id),
    approved BOOLEAN NOT NULL,
    reviewer TEXT NOT NULL CHECK (btrim(reviewer) <> ''),
    reason TEXT NOT NULL CHECK (btrim(reason) <> ''),
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX image_publication_reviews_latest ON image_publication_reviews (image_id, sequence DESC);

CREATE TRIGGER observation_images_immutable BEFORE UPDATE OR DELETE ON observation_images
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
CREATE TRIGGER image_publication_reviews_immutable BEFORE UPDATE OR DELETE ON image_publication_reviews
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();

CREATE VIEW publishable_observation_images AS
SELECT i.id, i.checksum
FROM observation_images i
JOIN observations o ON o.id = i.observation_id
JOIN observation_reviews r ON r.observation_id = o.id
JOIN catalog_reviewed_observations cr ON cr.review_id = r.id
WHERE cr.active AND o.source_kind = 'label_transcription';

CREATE VIEW public_evidence_previews AS
SELECT i.id, i.checksum FROM publishable_observation_images i
JOIN LATERAL (
    SELECT approved FROM image_publication_reviews r WHERE r.image_id = i.id
    ORDER BY sequence DESC LIMIT 1
) latest ON latest.approved;
