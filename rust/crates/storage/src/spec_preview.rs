use chrono::{DateTime, Utc};
use labeldiff_domain::{
    LabelSnapshot,
    purchase_spec::{PROTEIN_CLAIM_FIELD, PriceContext},
};
use serde::Deserialize;
use sqlx::{
    PgExecutor,
    types::{Json, Uuid},
};

#[derive(Debug, Deserialize)]
pub struct PreviewClaim {
    pub field: String,
    pub observation_id: Uuid,
    pub claim_id: Uuid,
    pub source_kind: String,
    pub complete: bool,
}

#[derive(sqlx::FromRow)]
pub struct PreviewVersion {
    pub item_id: Uuid,
    pub version_id: Uuid,
    pub snapshot: Json<LabelSnapshot>,
    pub identity_observation: Option<Uuid>,
    pub identity_source_kind: Option<String>,
    pub claims: Json<Vec<PreviewClaim>>,
}

/// Obtain bounded version snapshots and their publishable field provenance for an entire page.
pub async fn preview_versions<'e>(
    executor: impl PgExecutor<'e>,
    items: &[Uuid],
    limit_per_item: i64,
) -> Result<Vec<PreviewVersion>, sqlx::Error> {
    sqlx::query_as(
        "WITH selected AS MATERIALIZED (
             SELECT v.trade_item_id, v.id, v.created_at, v.snapshot
             FROM unnest($1::uuid[]) AS item(id)
             CROSS JOIN LATERAL (
                 SELECT v.trade_item_id, v.id, v.created_at, v.snapshot
                 FROM label_versions v WHERE v.trade_item_id = item.id
                   AND EXISTS (SELECT FROM catalog_reviewed_observations c
                       WHERE c.trade_item_id = item.id AND c.label_version_id = v.id AND c.active)
                 ORDER BY v.created_at DESC, v.id DESC LIMIT $2
             ) v
         )
         SELECT v.trade_item_id AS item_id, v.id AS version_id, v.snapshot,
             identity.observation_id AS identity_observation, identity.source_kind AS identity_source_kind,
             COALESCE(evidence.claims, '[]'::jsonb) AS claims
         FROM selected v
         LEFT JOIN LATERAL (
             SELECT r.observation_id, c.source_kind
             FROM catalog_reviewed_observations c JOIN observation_reviews r ON r.id = c.review_id
             WHERE c.trade_item_id = v.trade_item_id AND c.label_version_id = v.id AND c.active
               AND NOT EXISTS (SELECT FROM contributions own WHERE own.observation_id = r.observation_id)
             ORDER BY (c.source_kind = 'label_transcription') DESC, r.decided_at DESC, r.id
             LIMIT 1
         ) identity ON true
         LEFT JOIN LATERAL (
             SELECT jsonb_agg(to_jsonb(best) ORDER BY best.field) AS claims
             FROM (
                 SELECT DISTINCT ON (f.field) f.field, f.observation_id, f.id AS claim_id,
                     origin.source_kind, flag.observation_id IS NULL AS complete
                 FROM catalog_reviewed_observations c
                 JOIN observation_reviews r ON r.id = c.review_id
                 JOIN version_claim_links l ON l.observation_id = r.observation_id
                 JOIN field_claims f ON f.id = l.claim_id
                 JOIN observations origin ON origin.id = f.observation_id
                 JOIN observation_reviews original_review ON original_review.observation_id = origin.id
                      AND original_review.action IN ('accept', 'correct')
                 JOIN sources s ON s.id = origin.source_id AND s.publication_hold_reason IS NULL
                 LEFT JOIN observation_review_flags flag ON flag.observation_id = origin.id
                 WHERE c.trade_item_id = v.trade_item_id AND c.label_version_id = v.id
                   AND c.active AND f.field = ANY($3::text[])
                 ORDER BY f.field, (origin.source_kind = 'label_transcription') DESC,
                          (flag.observation_id IS NULL) DESC, original_review.decided_at DESC, f.id
             ) best
         ) evidence ON true
         ORDER BY v.trade_item_id, v.created_at DESC, v.id DESC",
    )
    .bind(items)
    .bind(limit_per_item)
    .bind(["ingredients", "net_quantity", PROTEIN_CLAIM_FIELD].as_slice())
    .fetch_all(executor)
    .await
}

#[derive(sqlx::FromRow)]
pub struct PreviewOffer {
    pub item_id: Uuid,
    pub id: Uuid,
    pub listing_id: Uuid,
    pub retailer: String,
    pub observed_at: DateTime<Utc>,
    pub recorded_at: DateTime<Utc>,
    pub amount_paise: i32,
    pub availability: String,
    pub conditional: bool,
}

/// The newest sale per listing at the exact location. Even an unmapped newer sale
/// supersedes an older price in that same listing and scope.
pub async fn preview_offers<'e>(
    executor: impl PgExecutor<'e>,
    items: &[Uuid],
    context: &PriceContext,
    as_of: DateTime<Utc>,
    limit_per_item: i64,
) -> Result<Vec<PreviewOffer>, sqlx::Error> {
    let (scope, location) = context.location_scope.storage_key();
    sqlx::query_as(
        "SELECT item.id AS item_id, p.id, p.listing_id, p.retailer, p.observed_at, p.recorded_at,
             p.amount_paise, p.availability, p.conditional
         FROM unnest($1::uuid[]) AS item(id)
         CROSS JOIN LATERAL (
             SELECT p.id, p.listing_id, r.retailer_key AS retailer, p.observed_at, p.recorded_at,
                 p.amount_paise, p.availability, p.promotions <> '[]'::jsonb AS conditional
             FROM mapped_sale_prices p JOIN retailers r ON r.id = p.retailer_id
             WHERE p.trade_item_id = item.id AND p.market = $2 AND p.currency = $3
               AND p.location_scope = $4 AND p.location_key = $5 AND p.observed_at <= $6
               AND NOT EXISTS (
                   SELECT FROM price_observations newer
                   JOIN sources newer_source ON newer_source.id = newer.source_id
                       AND newer_source.publication_hold_reason IS NULL
                   WHERE newer.listing_id = p.listing_id AND newer.price_kind = 'sale'
                     AND newer.location_scope = p.location_scope AND newer.location_key = p.location_key
                     AND newer.currency = p.currency AND newer.observed_at <= $6
                     AND (newer.observed_at, newer.recorded_at, newer.id) > (p.observed_at, p.recorded_at, p.id)
               )
             ORDER BY p.observed_at DESC, p.recorded_at DESC, p.id DESC LIMIT $7
         ) p",
    )
    .bind(items)
    .bind(context.market.code())
    .bind(context.currency.code())
    .bind(scope)
    .bind(location)
    .bind(as_of)
    .bind(limit_per_item)
    .fetch_all(executor)
    .await
}
