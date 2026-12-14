-- Use psql -XAt -v ON_ERROR_STOP=1 "$DATABASE_URL" -f scripts/catalog-quality.sql.
WITH claims AS (
    SELECT o.id, o.trade_item_id, o.source_id, o.category, o.source_kind,
           r.action, r.replaces_observation_id, r.id AS review_id, s.source_key,
           cr.active IS TRUE AS eligible_review,
           EXISTS (SELECT FROM observation_images i WHERE i.observation_id = o.id)
             OR EXISTS (SELECT FROM observation_ocr_candidates c WHERE c.observation_id = o.id) AS image_backed,
           EXISTS (SELECT FROM field_claims f WHERE f.observation_id = o.id AND f.field = 'ingredients') AS ingredients,
           EXISTS (SELECT FROM field_claims f WHERE f.observation_id = o.id AND starts_with(f.field, 'nutrient:')) AS nutrition,
           EXISTS (SELECT FROM field_claims f WHERE f.observation_id = o.id AND f.field = 'net_quantity') AS quantity,
           COALESCE(o.observed_at::date, o.observed_on) AS observation_date
    FROM observations o JOIN sources s ON s.id = o.source_id
    LEFT JOIN observation_reviews r ON r.observation_id = o.id
    LEFT JOIN catalog_reviewed_observations cr ON cr.review_id = r.id
), coverage AS (
    SELECT source_key, COALESCE(category, 'uncategorized') AS category,
           count(*) AS observations, count(DISTINCT trade_item_id) AS items,
           count(*) FILTER (WHERE review_id IS NULL) AS pending,
           count(*) FILTER (WHERE action = 'reject') AS rejected,
           count(*) FILTER (WHERE eligible_review) AS active_reviewed,
           count(DISTINCT trade_item_id) FILTER (WHERE source_key = 'physical_capture'
               AND source_kind = 'label_transcription' AND image_backed AND eligible_review) AS reviewed_physical_items,
           count(*) FILTER (WHERE ingredients) AS with_ingredient_claim,
           count(*) FILTER (WHERE nutrition) AS with_nutrition_claim,
           count(*) FILTER (WHERE quantity) AS with_pack_quantity,
           count(*) FILTER (WHERE observation_date IS NULL) AS unknown_observation_date,
           count(*) FILTER (WHERE replaces_observation_id IS NOT NULL) AS transcription_corrections
    FROM claims GROUP BY source_key, category
), conflicts AS (
    SELECT s.source_key, count(*) AS unresolved
    FROM open_identity_conflicts c JOIN sources s ON s.id = c.source_id GROUP BY s.source_key
)
SELECT jsonb_pretty(jsonb_build_object(
    'coverage', COALESCE((SELECT jsonb_agg(to_jsonb(coverage) ORDER BY source_key, category) FROM coverage), '[]'::jsonb),
    'unresolved_conflicts', COALESCE((SELECT jsonb_agg(to_jsonb(conflicts) ORDER BY source_key) FROM conflicts), '[]'::jsonb),
    'published_items', (SELECT count(*) FROM catalog_products),
    'active_gtins', (SELECT count(*) FROM identifiers WHERE namespace = 'gtin' AND scope = '' AND retired_at IS NULL),
    'items_without_active_gtin', (SELECT count(*) FROM trade_items t WHERE NOT EXISTS (
        SELECT FROM identifiers i WHERE i.trade_item_id = t.id AND i.namespace = 'gtin' AND i.scope = '' AND i.retired_at IS NULL
    ))
));
