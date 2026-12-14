CREATE TABLE consumer_accounts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    key_hash BYTEA NOT NULL UNIQUE CHECK (octet_length(key_hash) = 32),
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);

INSERT INTO sources (source_key, name) VALUES ('consumer_contribution', 'Consumer label submission');

CREATE TABLE contributions (
    observation_id UUID PRIMARY KEY,
    trade_item_id UUID NOT NULL,
    owner_id UUID NOT NULL REFERENCES consumer_accounts(id),
    submission_key UUID NOT NULL,
    input_hash BYTEA NOT NULL CHECK (octet_length(input_hash) = 32),
    reference_observation_id UUID,
    notes TEXT CHECK (octet_length(notes) BETWEEN 1 AND 2048),
    consent_version INTEGER NOT NULL CHECK (consent_version = 1),
    submitted_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (owner_id, submission_key),
    FOREIGN KEY (observation_id, trade_item_id) REFERENCES observations(id, trade_item_id),
    FOREIGN KEY (reference_observation_id, trade_item_id) REFERENCES observations(id, trade_item_id)
);
CREATE INDEX contributions_by_owner
    ON contributions (owner_id, submitted_at DESC, observation_id DESC);

ALTER TABLE observation_images ADD UNIQUE (id, observation_id, panel);
CREATE TABLE contribution_images (
    observation_id UUID NOT NULL REFERENCES contributions(observation_id),
    panel TEXT NOT NULL,
    image_id UUID NOT NULL,
    PRIMARY KEY (observation_id, panel),
    FOREIGN KEY (image_id, observation_id, panel) REFERENCES observation_images(id, observation_id, panel)
);

CREATE OR REPLACE VIEW catalog_reviewed_observations AS
SELECT r.trade_item_id, ov.label_version_id, o.source_id, o.source_kind, o.category,
       o.observed_on, o.observed_at, r.decided_at, r.id AS review_id,
       prior.label_version_id AS corrects_version_id,
       NOT EXISTS (SELECT FROM observation_reviews correction WHERE correction.replaces_observation_id = o.id) AS active
FROM observation_reviews r
JOIN observations o ON o.id = r.observation_id
JOIN sources s ON s.id = o.source_id
JOIN observation_versions ov ON ov.observation_id = o.id
LEFT JOIN observation_versions prior ON prior.observation_id = r.replaces_observation_id
WHERE r.action IN ('accept', 'correct') AND s.publication_hold_reason IS NULL
  AND NOT EXISTS (
      SELECT FROM version_claim_links l
      JOIN field_claims f ON f.id = l.claim_id
      JOIN observations inherited ON inherited.id = f.observation_id
      JOIN sources inherited_source ON inherited_source.id = inherited.source_id
      WHERE l.observation_id = o.id AND inherited_source.publication_hold_reason IS NOT NULL
  );

CREATE OR REPLACE VIEW publishable_observation_images AS
SELECT i.id, i.checksum
FROM observation_images i
JOIN observations o ON o.id = i.observation_id
JOIN observation_reviews r ON r.observation_id = o.id
JOIN catalog_reviewed_observations cr ON cr.review_id = r.id
WHERE cr.active AND o.source_kind = 'label_transcription'
  AND NOT EXISTS (SELECT FROM contributions c WHERE c.observation_id = o.id);
