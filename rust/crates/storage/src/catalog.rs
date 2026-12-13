use chrono::{DateTime, Utc};
use labeldiff_domain::ProductCategory;
use serde_json::Value;
use sqlx::{PgPool, types::Uuid};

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
}

#[derive(sqlx::FromRow)]
pub struct CatalogVersion {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub active: bool,
    pub corrects: Vec<Uuid>,
    pub sources: Value,
    pub snapshot: Option<Value>,
}

pub struct HistoryCursor {
    pub time: DateTime<Utc>,
    pub id: Uuid,
}

pub async fn search_products(
    pool: &PgPool,
    query: Option<&str>,
    category: Option<ProductCategory>,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<CatalogProduct>, sqlx::Error> {
    sqlx::query_as(
        "WITH page AS MATERIALIZED (
             SELECT p.trade_item_id FROM published_item_search p
             WHERE ($1 IS NULL OR p.search_document @@ plainto_tsquery('simple', $1))
               AND EXISTS (SELECT FROM catalog_reviewed_observations r
                    WHERE r.trade_item_id = p.trade_item_id AND r.active AND ($2 IS NULL OR r.category = $2))
               AND ($3 IS NULL OR p.trade_item_id > $3)
             ORDER BY p.trade_item_id LIMIT $4
         )
         SELECT c.* FROM page p JOIN catalog_products c ON c.id = p.trade_item_id ORDER BY c.id",
    )
    .bind(query)
    .bind(category.map(ProductCategory::code))
    .bind(after)
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn published_product(
    pool: &PgPool,
    item: Uuid,
) -> Result<Option<CatalogProduct>, sqlx::Error> {
    sqlx::query_as("SELECT * FROM catalog_products WHERE id = $1")
        .bind(item)
        .fetch_optional(pool)
        .await
}

pub enum PublishedGtin {
    Missing,
    Ambiguous,
    Item(Uuid),
}

pub async fn published_gtin(pool: &PgPool, canonical: &str) -> Result<PublishedGtin, sqlx::Error> {
    let item = sqlx::query_as::<_, (Uuid, bool)>(
        "SELECT i.trade_item_id, EXISTS (SELECT FROM open_identity_conflicts c WHERE c.canonical_value = i.canonical_value)
         FROM identifiers i JOIN sources s ON s.id = i.source_id AND s.publication_hold_reason IS NULL
         WHERE i.namespace = 'gtin' AND i.scope = '' AND i.canonical_value = $1 AND i.retired_at IS NULL
           AND EXISTS (SELECT FROM catalog_reviewed_observations r WHERE r.trade_item_id = i.trade_item_id AND r.active)",
    ).bind(canonical).fetch_optional(pool).await?;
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

pub async fn published_versions(
    pool: &PgPool,
    item: Uuid,
    before: Option<HistoryCursor>,
    limit: i64,
    exact: Option<Uuid>,
) -> Result<Vec<CatalogVersion>, sqlx::Error> {
    sqlx::query_as(
        "WITH page AS MATERIALIZED (
            SELECT v.id, v.created_at, CASE WHEN $5 IS NOT NULL THEN v.snapshot END AS snapshot
            FROM label_versions v
            WHERE v.trade_item_id = $1 AND ($5 IS NULL OR v.id = $5)
              AND ($2 IS NULL OR (v.created_at, v.id) < ($2, $3))
              AND EXISTS (SELECT FROM catalog_reviewed_observations r WHERE r.trade_item_id = $1 AND r.label_version_id = v.id)
            ORDER BY v.created_at DESC, v.id DESC LIMIT $4
         )
         SELECT p.id, p.created_at, p.snapshot, review.active, review.corrects,
             COALESCE(summaries.sources, '[]'::jsonb) AS sources
         FROM page p
         CROSS JOIN LATERAL (
             SELECT bool_or(r.active) AS active,
                    COALESCE(array_agg(DISTINCT r.corrects_version_id ORDER BY r.corrects_version_id)
                       FILTER (WHERE r.corrects_version_id IS NOT NULL), ARRAY[]::uuid[]) AS corrects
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
    ).bind(item).bind(before.as_ref().map(|b| b.time)).bind(before.as_ref().map(|b| b.id)).bind(limit).bind(exact)
        .fetch_all(pool).await
}
