CREATE TABLE published_item_search (
    trade_item_id UUID PRIMARY KEY REFERENCES trade_items(id),
    search_document TSVECTOR NOT NULL
);

CREATE INDEX published_item_search_document ON published_item_search USING GIN (search_document);
CREATE INDEX identifiers_gtin_history ON identifiers (canonical_value)
    WHERE namespace = 'gtin' AND scope = '';
CREATE INDEX label_versions_by_item_time ON label_versions (trade_item_id, created_at DESC, id DESC);

CREATE VIEW catalog_documents AS
SELECT t.id AS trade_item_id,
       to_tsvector('simple', b.name_key || ' ' || f.name_key || ' ' || v.name_key) AS search_document
FROM trade_items t JOIN variants v ON v.id = t.variant_id
JOIN families f ON f.id = v.family_id JOIN brands b ON b.id = f.brand_id;

INSERT INTO published_item_search (trade_item_id, search_document)
SELECT d.trade_item_id, d.search_document FROM catalog_documents d
WHERE EXISTS (SELECT FROM observation_reviews r WHERE r.trade_item_id = d.trade_item_id AND r.action IN ('accept', 'correct'));

CREATE FUNCTION index_published_item() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO published_item_search (trade_item_id, search_document)
    SELECT d.trade_item_id, d.search_document FROM catalog_documents d WHERE d.trade_item_id = NEW.trade_item_id
    ON CONFLICT (trade_item_id) DO NOTHING;
    RETURN NEW;
END;
$$;

CREATE TRIGGER index_item_on_acceptance AFTER INSERT ON observation_reviews
    FOR EACH ROW WHEN (NEW.action IN ('accept', 'correct')) EXECUTE FUNCTION index_published_item();

CREATE VIEW catalog_reviewed_observations AS
SELECT r.trade_item_id, ov.label_version_id, o.source_id, o.source_kind, o.category,
       o.observed_on, o.observed_at, r.decided_at, r.id AS review_id,
       prior.label_version_id AS corrects_version_id,
       NOT EXISTS (SELECT FROM observation_reviews correction WHERE correction.replaces_observation_id = o.id) AS active
FROM observation_reviews r
JOIN observations o ON o.id = r.observation_id
JOIN observation_versions ov ON ov.observation_id = o.id
LEFT JOIN observation_versions prior ON prior.observation_id = r.replaces_observation_id
WHERE r.action IN ('accept', 'correct');

CREATE VIEW catalog_products AS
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
    WHERE i.trade_item_id = t.id AND i.namespace = 'gtin' AND i.scope = '' AND i.retired_at IS NULL
      AND NOT EXISTS (SELECT FROM open_identity_conflicts c WHERE c.canonical_value = i.canonical_value)
) barcodes;
