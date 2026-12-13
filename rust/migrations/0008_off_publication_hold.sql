ALTER TABLE sources ADD COLUMN publication_hold_reason TEXT CHECK (btrim(publication_hold_reason) <> '');

INSERT INTO sources (source_key, name, publication_hold_reason)
VALUES ('open_food_facts', 'Open Food Facts', 'Database redistribution and image rights review pending')
ON CONFLICT (source_key) DO UPDATE SET publication_hold_reason = EXCLUDED.publication_hold_reason;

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
WHERE r.action IN ('accept', 'correct') AND s.publication_hold_reason IS NULL;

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
      AND NOT EXISTS (SELECT FROM open_identity_conflicts c WHERE c.canonical_value = i.canonical_value)
) barcodes
WHERE labels.active_versions > 0;
