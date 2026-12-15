use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{PgPool, types::Uuid};

use crate::saved_specs::SavedError;

#[derive(sqlx::FromRow)]
pub struct WatchedItem {
    pub item_id: Uuid,
    pub added_at: DateTime<Utc>,
    pub product: Option<Value>,
    pub saved_result: Option<Value>,
}

pub async fn list(
    pool: &PgPool,
    owner: Uuid,
    after: Option<Uuid>,
) -> Result<Vec<WatchedItem>, SavedError> {
    Ok(sqlx::query_as(
        "WITH page AS MATERIALIZED (
             SELECT trade_item_id, added_at FROM watchlist_items
             WHERE owner_id = $1 AND ($2 IS NULL OR trade_item_id > $2)
             ORDER BY trade_item_id LIMIT 21
         )
         SELECT w.trade_item_id AS item_id, w.added_at,
             CASE WHEN p.id IS NOT NULL THEN jsonb_build_object(
                 'brand', p.brand, 'family', p.family, 'variant', p.variant,
                 'pack_count', p.pack_count, 'each_amount', p.each_amount, 'each_unit', p.each_unit
             ) END AS product,
             latest.result AS saved_result
         FROM page w LEFT JOIN catalog_products p ON p.id = w.trade_item_id
         LEFT JOIN LATERAL (
             SELECT jsonb_build_object(
                 'spec_id', s.id, 'version_id', v.id, 'evaluation_id', e.id,
                 'spec_name', v.specification ->> 'name', 'evaluated_at', e.evaluated_at,
                 'state', m.state, 'price_stale', COALESCE(CURRENT_TIMESTAMP > m.price_valid_until, false),
                 'candidate', m.details
             ) AS result
             FROM visible_saved_match_results m JOIN match_evaluations e ON e.id = m.evaluation_id
             JOIN purchase_spec_versions v ON v.id = e.spec_version_id
             JOIN purchase_specs s ON s.id = v.spec_id
             WHERE m.trade_item_id = w.trade_item_id AND s.owner_id = $1 AND s.deleted_at IS NULL
               AND (v.specification ->> 'category') = ANY(p.categories)
               AND NOT EXISTS (
                   SELECT FROM purchase_spec_versions later WHERE later.spec_id = v.spec_id AND later.revision > v.revision
               )
             ORDER BY e.evaluated_at DESC, e.id DESC LIMIT 1
         ) latest ON true
         ORDER BY w.trade_item_id",
    ).bind(owner).bind(after).fetch_all(pool).await?)
}

pub async fn add(pool: &PgPool, owner: Uuid, item: Uuid) -> Result<(), SavedError> {
    let exists: bool = sqlx::query_scalar(
        "WITH added AS (
             INSERT INTO watchlist_items (owner_id, trade_item_id)
             SELECT $1, id FROM catalog_products WHERE id = $2
             ON CONFLICT (owner_id, trade_item_id) DO NOTHING
             RETURNING trade_item_id
         )
         SELECT EXISTS (SELECT FROM added) OR EXISTS (SELECT FROM catalog_products WHERE id = $2)",
    )
    .bind(owner)
    .bind(item)
    .fetch_one(pool)
    .await?;
    if exists {
        Ok(())
    } else {
        Err(SavedError::NotFound)
    }
}

pub async fn remove(pool: &PgPool, owner: Uuid, item: Uuid) -> Result<(), SavedError> {
    sqlx::query("DELETE FROM watchlist_items WHERE owner_id = $1 AND trade_item_id = $2")
        .bind(owner)
        .bind(item)
        .execute(pool)
        .await?;
    Ok(())
}
