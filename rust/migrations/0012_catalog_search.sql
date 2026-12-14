CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE OR REPLACE VIEW catalog_documents AS
SELECT t.id AS trade_item_id,
       to_tsvector('simple', b.name_key || ' ' || f.name_key || ' ' || v.name_key) AS search_document,
       b.name_key || ' ' || f.name_key || ' ' || v.name_key AS search_text
FROM trade_items t JOIN variants v ON v.id = t.variant_id
JOIN families f ON f.id = v.family_id JOIN brands b ON b.id = f.brand_id;

ALTER TABLE published_item_search ADD COLUMN search_text TEXT NOT NULL DEFAULT '';
UPDATE published_item_search p SET search_text = d.search_text
FROM catalog_documents d WHERE d.trade_item_id = p.trade_item_id;
CREATE INDEX published_item_search_trigrams ON published_item_search USING GIN (search_text gin_trgm_ops);

CREATE OR REPLACE FUNCTION index_published_item() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO published_item_search (trade_item_id, search_document, search_text)
    SELECT d.trade_item_id, d.search_document, d.search_text FROM catalog_documents d WHERE d.trade_item_id = NEW.trade_item_id
    ON CONFLICT (trade_item_id) DO NOTHING;
    RETURN NEW;
END;
$$;

CREATE VIEW catalog_products_with_evidence AS
SELECT c.*, EXISTS(
    SELECT FROM catalog_reviewed_observations r
    WHERE r.trade_item_id = c.id AND r.active AND r.source_kind = 'label_transcription'
) AS reviewed_label
FROM catalog_products c;
