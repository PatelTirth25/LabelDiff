CREATE TABLE purchase_specs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    owner_id UUID NOT NULL REFERENCES consumer_accounts(id),
    create_key UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    deleted_at TIMESTAMPTZ,
    monitoring_enabled BOOLEAN NOT NULL DEFAULT true,
    CHECK (deleted_at IS NULL OR NOT monitoring_enabled),
    UNIQUE (owner_id, create_key)
);
CREATE INDEX purchase_specs_by_owner ON purchase_specs (owner_id, id) WHERE deleted_at IS NULL;

CREATE TABLE purchase_spec_versions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    spec_id UUID NOT NULL REFERENCES purchase_specs(id),
    revision INTEGER NOT NULL CHECK (revision > 0),
    base_version_id UUID,
    submission_key UUID NOT NULL,
    specification JSONB NOT NULL CHECK (jsonb_typeof(specification) = 'object'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK ((revision = 1) = (base_version_id IS NULL)),
    UNIQUE (spec_id, id),
    UNIQUE (spec_id, revision),
    UNIQUE (spec_id, submission_key),
    FOREIGN KEY (spec_id, base_version_id) REFERENCES purchase_spec_versions(spec_id, id)
);

CREATE TABLE match_evaluations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    spec_version_id UUID NOT NULL REFERENCES purchase_spec_versions(id),
    submission_key UUID NOT NULL,
    ruleset_version SMALLINT NOT NULL CHECK (ruleset_version > 0),
    evaluated_at TIMESTAMPTZ NOT NULL,
    page_limit SMALLINT NOT NULL CHECK (page_limit BETWEEN 1 AND 16),
    has_more BOOLEAN NOT NULL,
    UNIQUE (spec_version_id, submission_key)
);
CREATE INDEX match_evaluations_by_version
    ON match_evaluations (spec_version_id, evaluated_at DESC, id DESC);

CREATE TABLE match_results (
    evaluation_id UUID NOT NULL REFERENCES match_evaluations(id),
    trade_item_id UUID NOT NULL REFERENCES trade_items(id),
    position SMALLINT NOT NULL CHECK (position BETWEEN 0 AND 15),
    state TEXT NOT NULL CHECK (state IN ('match', 'mismatch', 'unknown')),
    details JSONB NOT NULL CHECK (jsonb_typeof(details) = 'object'),
    label_version_ids UUID[] NOT NULL,
    observation_ids UUID[] NOT NULL,
    price_observation_ids UUID[] NOT NULL,
    price_valid_until TIMESTAMPTZ,
    PRIMARY KEY (evaluation_id, trade_item_id),
    UNIQUE (evaluation_id, position)
);
CREATE INDEX match_results_by_trade_item ON match_results (trade_item_id, evaluation_id);

CREATE TABLE watchlist_items (
    owner_id UUID NOT NULL REFERENCES consumer_accounts(id),
    trade_item_id UUID NOT NULL REFERENCES trade_items(id),
    added_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (owner_id, trade_item_id)
);

CREATE TRIGGER purchase_spec_versions_immutable BEFORE UPDATE OR DELETE ON purchase_spec_versions
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
CREATE TRIGGER match_evaluations_immutable BEFORE UPDATE OR DELETE ON match_evaluations
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
CREATE TRIGGER match_results_immutable BEFORE UPDATE OR DELETE ON match_results
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();

-- Keep the frozen results for audit while withholding details whose evidence is now on hold.
CREATE VIEW visible_saved_match_results AS
SELECT m.* FROM match_results m
WHERE EXISTS (SELECT FROM catalog_products p WHERE p.id = m.trade_item_id)
  AND NOT EXISTS (
      SELECT FROM unnest(m.label_version_ids) AS label(id)
      WHERE NOT EXISTS (
          SELECT FROM catalog_reviewed_observations r
          WHERE r.trade_item_id = m.trade_item_id AND r.label_version_id = label.id
      )
  )
  AND NOT EXISTS (
      SELECT FROM unnest(m.observation_ids) AS origin(id)
      WHERE NOT EXISTS (
          SELECT FROM observation_reviews review
          JOIN catalog_reviewed_observations r ON r.review_id = review.id
          WHERE review.observation_id = origin.id AND r.trade_item_id = m.trade_item_id
      )
  )
  AND NOT EXISTS (
      SELECT FROM unnest(m.price_observation_ids) AS price(id)
      JOIN price_observations p ON p.id = price.id JOIN sources s ON s.id = p.source_id
      WHERE s.publication_hold_reason IS NOT NULL
  );
