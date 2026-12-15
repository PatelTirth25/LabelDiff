-- Existing sources without a recorded approval remain eligible for local review.
UPDATE sources s SET publication_hold_reason = 'Source publication rights review pending'
WHERE publication_hold_reason IS NULL
  AND source_key <> 'consumer_contribution'
  AND source_key <> 'synthetic' AND NOT starts_with(source_key, 'synthetic-')
  AND NOT starts_with(source_key, 'price/synthetic/')
  AND NOT EXISTS (
      SELECT FROM receipt_imports rr
      WHERE s.source_key = 'price/authorized_receipt/' || rr.source_key AND rr.succeeded_at IS NOT NULL
  );

ALTER TABLE consumer_accounts ALTER COLUMN key_hash DROP NOT NULL,
    ADD COLUMN deleted_at TIMESTAMPTZ,
    ADD CHECK ((deleted_at IS NULL) = (key_hash IS NOT NULL));

ALTER TABLE contributions ALTER COLUMN owner_id DROP NOT NULL,
    ALTER COLUMN submission_key DROP NOT NULL,
    ALTER COLUMN input_hash DROP NOT NULL,
    ADD CHECK ((owner_id IS NULL AND submission_key IS NULL AND input_hash IS NULL AND notes IS NULL)
        OR (owner_id IS NOT NULL AND submission_key IS NOT NULL AND input_hash IS NOT NULL));

-- A pending authenticated request cannot recreate owner records during erasure.
CREATE FUNCTION require_live_account() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    PERFORM id FROM consumer_accounts WHERE id = NEW.owner_id AND deleted_at IS NULL FOR KEY SHARE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'consumer account unavailable' USING ERRCODE = '23503';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER contributions_live_owner BEFORE INSERT ON contributions
    FOR EACH ROW EXECUTE FUNCTION require_live_account();
CREATE TRIGGER purchase_specs_live_owner BEFORE INSERT ON purchase_specs
    FOR EACH ROW EXECUTE FUNCTION require_live_account();
CREATE TRIGGER watchlist_live_owner BEFORE INSERT ON watchlist_items
    FOR EACH ROW EXECUTE FUNCTION require_live_account();
CREATE TRIGGER digest_live_owner BEFORE INSERT ON digest_settings
    FOR EACH ROW EXECUTE FUNCTION require_live_account();

CREATE FUNCTION protect_private_spec_history() RETURNS TRIGGER LANGUAGE plpgsql AS $$
DECLARE
    owner_version UUID;
BEGIN
    IF TG_OP = 'DELETE' THEN
        CASE TG_TABLE_NAME
            WHEN 'purchase_spec_versions' THEN owner_version := OLD.id;
            WHEN 'match_evaluations' THEN owner_version := OLD.spec_version_id;
            WHEN 'match_results' THEN
                SELECT spec_version_id INTO owner_version FROM match_evaluations WHERE id = OLD.evaluation_id;
        END CASE;
        IF EXISTS (
            SELECT FROM purchase_spec_versions v JOIN purchase_specs s ON s.id = v.spec_id
            JOIN consumer_accounts a ON a.id = s.owner_id
            WHERE v.id = owner_version AND a.deleted_at IS NOT NULL
        ) THEN
            RETURN OLD;
        END IF;
    END IF;
    RAISE EXCEPTION 'private spec history is immutable';
END;
$$;
CREATE OR REPLACE TRIGGER purchase_spec_versions_immutable BEFORE UPDATE OR DELETE ON purchase_spec_versions
    FOR EACH ROW EXECUTE FUNCTION protect_private_spec_history();
CREATE OR REPLACE TRIGGER match_evaluations_immutable BEFORE UPDATE OR DELETE ON match_evaluations
    FOR EACH ROW EXECUTE FUNCTION protect_private_spec_history();
CREATE OR REPLACE TRIGGER match_results_immutable BEFORE UPDATE OR DELETE ON match_results
    FOR EACH ROW EXECUTE FUNCTION protect_private_spec_history();

ALTER TABLE reevaluation_jobs DROP CONSTRAINT reevaluation_jobs_spec_version_id_fkey,
    ADD FOREIGN KEY (spec_version_id) REFERENCES purchase_spec_versions(id) ON DELETE CASCADE;

CREATE VIEW withdrawn_contributions AS
SELECT observation_id FROM contributions WHERE owner_id IS NULL;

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
  AND NOT EXISTS (SELECT FROM withdrawn_contributions w WHERE w.observation_id = o.id)
  AND NOT EXISTS (
      SELECT FROM version_claim_links l
      JOIN field_claims f ON f.id = l.claim_id
      JOIN observations inherited ON inherited.id = f.observation_id
      JOIN sources inherited_source ON inherited_source.id = inherited.source_id
      LEFT JOIN withdrawn_contributions w ON w.observation_id = inherited.id
      WHERE l.observation_id = o.id AND (inherited_source.publication_hold_reason IS NOT NULL OR w.observation_id IS NOT NULL)
  );

CREATE TABLE consumer_auth_limits (
    action TEXT PRIMARY KEY CHECK (action IN ('login', 'register')),
    time_bucket TIMESTAMPTZ NOT NULL,
    attempts INTEGER NOT NULL CHECK (attempts > 0)
);

CREATE VIEW public_identity_conflicts AS
SELECT c.* FROM open_identity_conflicts c
JOIN sources s ON s.id = c.source_id AND s.publication_hold_reason IS NULL;

CREATE OR REPLACE VIEW catalog_products AS
SELECT p.trade_item_id AS id, b.name AS brand, f.name AS family, v.name AS variant, t.market,
       t.pack_count, t.each_amount::text AS each_amount, t.each_unit,
       COALESCE(labels.categories, ARRAY[]::text[]) AS categories,
       labels.active_versions, COALESCE(barcodes.gtins, ARRAY[]::text[]) AS gtins
FROM published_item_search p
JOIN trade_items t ON t.id = p.trade_item_id
JOIN variants v ON v.id = t.variant_id
JOIN families f ON f.id = v.family_id
JOIN brands b ON b.id = f.brand_id
CROSS JOIN LATERAL (
    SELECT count(DISTINCT r.label_version_id) AS active_versions,
           array_agg(DISTINCT r.category ORDER BY r.category) FILTER (WHERE r.category IS NOT NULL) AS categories
    FROM catalog_reviewed_observations r WHERE r.trade_item_id = t.id AND r.active
) labels
CROSS JOIN LATERAL (
    SELECT array_agg(i.canonical_value ORDER BY i.canonical_value) AS gtins FROM identifiers i
    JOIN sources s ON s.id = i.source_id AND s.publication_hold_reason IS NULL
    WHERE i.trade_item_id = t.id AND i.namespace = 'gtin' AND i.scope = '' AND i.retired_at IS NULL
      AND NOT EXISTS (SELECT FROM public_identity_conflicts c WHERE c.canonical_value = i.canonical_value)
) barcodes
WHERE labels.active_versions > 0;

CREATE OR REPLACE VIEW ambiguous_retailer_listings AS
SELECT p.listing_id FROM price_observations p
JOIN sources s ON s.id = p.source_id AND s.publication_hold_reason IS NULL
GROUP BY p.listing_id
HAVING count(DISTINCT p.canonical_gtin) > 1 OR bool_or(p.mapping_state = 'incompatible_pack');
