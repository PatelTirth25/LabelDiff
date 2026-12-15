use chrono::{DateTime, NaiveDate, Utc};
use labeldiff_domain::ProductCategory;
use serde_json::Value;
use sqlx::{PgExecutor, PgPool, types::Uuid};

#[derive(sqlx::FromRow)]
pub struct CatalogProduct {
    pub id: Uuid,
    pub brand: String,
    pub family: String,
    pub variant: String,
    pub market: String,
    pub pack_count: i64,
    pub each_amount: String,
    pub each_unit: String,
    pub categories: Vec<String>,
    pub active_versions: i64,
    pub gtins: Vec<String>,
    pub reviewed_label: bool,
    pub search_rank: i32,
}

#[derive(sqlx::FromRow)]
pub struct CatalogVersion {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub active: bool,
    pub corrects: Vec<Uuid>,
    pub first_observed_on: Option<NaiveDate>,
    pub has_undated_observations: bool,
    pub sources: Value,
    pub snapshot: Option<Value>,
    pub evidence: Value,
}

pub struct ProductCursor {
    pub rank: i32,
    pub id: Uuid,
}

pub struct HistoryCursor {
    pub time: DateTime<Utc>,
    pub id: Uuid,
}

pub async fn search_products<'e>(
    executor: impl PgExecutor<'e>,
    query: Option<&str>,
    category: Option<ProductCategory>,
    after: Option<ProductCursor>,
    limit: i64,
) -> Result<Vec<CatalogProduct>, sqlx::Error> {
    sqlx::query_as(
        "WITH ranked AS (
             SELECT p.trade_item_id,
                    CASE WHEN $1 IS NULL OR p.search_document @@ plainto_tsquery('simple', $1) THEN 1 ELSE 0 END AS rank
             FROM published_item_search p
             WHERE ($1 IS NULL OR p.search_document @@ plainto_tsquery('simple', $1)
                    OR (char_length($1) >= 5 AND p.search_text %>> $1))
               AND EXISTS (SELECT FROM catalog_reviewed_observations r
                    WHERE r.trade_item_id = p.trade_item_id AND r.active AND ($2 IS NULL OR r.category = $2))
         ), page AS MATERIALIZED (
             SELECT trade_item_id, rank FROM ranked
             WHERE ($3 IS NULL OR rank < $4 OR (rank = $4 AND trade_item_id > $3))
             ORDER BY rank DESC, trade_item_id LIMIT $5
         )
         SELECT c.*, p.rank AS search_rank FROM page p JOIN catalog_products_with_evidence c ON c.id = p.trade_item_id
         ORDER BY p.rank DESC, c.id",
    )
    .bind(query)
    .bind(category.map(ProductCategory::code))
    .bind(after.as_ref().map(|cursor| cursor.id))
    .bind(after.as_ref().map(|cursor| cursor.rank))
    .bind(limit)
    .fetch_all(executor)
    .await
}

pub async fn published_product<'e>(
    executor: impl PgExecutor<'e>,
    item: Uuid,
) -> Result<Option<CatalogProduct>, sqlx::Error> {
    sqlx::query_as("SELECT *, 1 AS search_rank FROM catalog_products_with_evidence WHERE id = $1")
        .bind(item)
        .fetch_optional(executor)
        .await
}

pub enum PublishedGtin {
    Missing,
    Ambiguous,
    Item(Uuid),
}

pub async fn published_gtin<'e>(
    executor: impl PgExecutor<'e>,
    canonical: &str,
) -> Result<PublishedGtin, sqlx::Error> {
    let item = sqlx::query_as::<_, (Uuid, bool)>(
        "SELECT i.trade_item_id, EXISTS (SELECT FROM public_identity_conflicts c WHERE c.canonical_value = i.canonical_value)
         FROM identifiers i JOIN sources s ON s.id = i.source_id AND s.publication_hold_reason IS NULL
         WHERE i.namespace = 'gtin' AND i.scope = '' AND i.canonical_value = $1 AND i.retired_at IS NULL
           AND EXISTS (SELECT FROM catalog_reviewed_observations r WHERE r.trade_item_id = i.trade_item_id AND r.active)",
    ).bind(canonical).fetch_optional(executor).await?;
    Ok(match item {
        Some((_, true)) => PublishedGtin::Ambiguous,
        Some((id, false)) => PublishedGtin::Item(id),
        None => PublishedGtin::Missing,
    })
}

pub async fn published_item_exists(pool: &PgPool, item: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM catalog_reviewed_observations WHERE trade_item_id = $1 AND active)")
        .bind(item)
        .fetch_one(pool)
        .await
}

pub async fn published_versions<'e>(
    executor: impl PgExecutor<'e>,
    item: Uuid,
    before: Option<HistoryCursor>,
    limit: i64,
    exact: Option<Uuid>,
    active_only: bool,
) -> Result<Vec<CatalogVersion>, sqlx::Error> {
    sqlx::query_as(
        "WITH page AS MATERIALIZED (
            SELECT v.id, v.created_at, CASE WHEN $5 IS NOT NULL THEN v.snapshot END AS snapshot
            FROM label_versions v
            WHERE v.trade_item_id = $1 AND ($5 IS NULL OR v.id = $5)
              AND ($2 IS NULL OR (v.created_at, v.id) < ($2, $3))
              AND EXISTS (SELECT FROM catalog_reviewed_observations r WHERE r.trade_item_id = $1
                  AND r.label_version_id = v.id AND (NOT $6 OR r.active))
            ORDER BY v.created_at DESC, v.id DESC LIMIT $4
         )
         SELECT p.id, p.created_at, p.snapshot, review.active, review.corrects,
             review.first_observed_on, review.has_undated_observations,
             COALESCE(summaries.sources, '[]'::jsonb) AS sources,
             COALESCE(CASE WHEN $5 IS NOT NULL THEN (
                 SELECT jsonb_agg(to_jsonb(images) ORDER BY panel, id)
                 FROM (
                     SELECT i.id, i.panel FROM public_evidence_previews preview
                     JOIN observation_images i ON i.id = preview.id
                     JOIN observation_versions ov ON ov.observation_id = i.observation_id
                     WHERE ov.trade_item_id = $1 AND ov.label_version_id = p.id
                     ORDER BY i.panel, i.id LIMIT 20
                 ) images
             ) END, '[]'::jsonb) AS evidence
         FROM page p
         CROSS JOIN LATERAL (
             SELECT bool_or(r.active) AS active,
                    min(COALESCE(r.observed_on, (r.observed_at AT TIME ZONE 'Asia/Kolkata')::date)) AS first_observed_on,
                    bool_or(r.observed_on IS NULL AND r.observed_at IS NULL) AS has_undated_observations,
                    COALESCE(array_agg(DISTINCT r.corrects_version_id ORDER BY r.corrects_version_id)
                       FILTER (WHERE r.corrects_version_id <> p.id AND EXISTS (
                           SELECT FROM catalog_reviewed_observations previous
                           WHERE previous.trade_item_id = $1 AND previous.label_version_id = r.corrects_version_id
                       )), ARRAY[]::uuid[]) AS corrects
             FROM catalog_reviewed_observations r WHERE r.trade_item_id = $1 AND r.label_version_id = p.id
         ) review
         CROSS JOIN LATERAL (
             SELECT jsonb_agg(jsonb_build_object(
                 'name', s.name, 'kind', reviewed.source_kind, 'observed_on', reviewed.observed_on,
                 'observed_at', reviewed.observed_at, 'active', reviewed.active
             ) ORDER BY reviewed.source_id) AS sources
             FROM (
                 SELECT DISTINCT ON (r.source_id) r.source_id, r.source_kind, r.observed_on, r.observed_at, r.active
                 FROM catalog_reviewed_observations r WHERE r.trade_item_id = $1 AND r.label_version_id = p.id
                 ORDER BY r.source_id, r.active DESC, r.decided_at DESC, r.review_id DESC LIMIT 20
             ) reviewed JOIN sources s ON s.id = reviewed.source_id
         ) summaries
         ORDER BY p.created_at DESC, p.id DESC",
    ).bind(item).bind(before.as_ref().map(|b| b.time)).bind(before.as_ref().map(|b| b.id)).bind(limit).bind(exact).bind(active_only)
        .fetch_all(executor).await
}
