use labeldiff_domain::{PackQuantity, pricing::PriceObservation};
use serde_json::json;
use sqlx::{
    Acquire, PgConnection, PgPool,
    types::{Decimal, Uuid},
};
use thiserror::Error;

use crate::{PublishedGtin, identity::lock_gtin, published_gtin};

#[derive(Debug, Error)]
pub enum PriceWriteError {
    #[error("price source record was already recorded with different data")]
    RecordConflict,
    #[error("price database operation failed")]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, sqlx::FromRow)]
pub struct RecordedPrice {
    pub id: Uuid,
    pub listing_id: Uuid,
    pub trade_item_id: Option<Uuid>,
    pub mapping_state: String,
    pub replayed: bool,
}

#[derive(Clone, Copy)]
enum Mapping {
    Unresolved,
    Ambiguous,
    IncompatiblePack,
    Exact(Uuid),
}

impl Mapping {
    fn fields(self) -> (&'static str, Option<Uuid>) {
        match self {
            Self::Unresolved => ("unresolved", None),
            Self::Ambiguous => ("ambiguous", None),
            Self::IncompatiblePack => ("incompatible_pack", None),
            Self::Exact(item) => ("exact", Some(item)),
        }
    }
}

pub async fn record_price(
    pool: &PgPool,
    price: &PriceObservation,
) -> Result<RecordedPrice, PriceWriteError> {
    let mut tx = pool.begin().await?;
    let recorded = record_price_in(&mut tx, price).await?;
    if !recorded.replayed {
        tx.commit().await?;
    }
    Ok(recorded)
}

async fn record_price_in(
    conn: &mut PgConnection,
    price: &PriceObservation,
) -> Result<RecordedPrice, PriceWriteError> {
    let input = price.input();
    let hash = price.fingerprint();
    let source_key = format!("price/{}/{}", input.source_kind.code(), input.source_key);
    sqlx::query(
        "INSERT INTO sources (source_key, name, publication_hold_reason)
         VALUES ($1, $2, CASE WHEN $3 = 'synthetic' OR ($3 = 'authorized_receipt' AND
             EXISTS (SELECT FROM receipt_imports r WHERE r.source_key = $2)) THEN NULL
             ELSE 'Price source publication rights review pending' END)
         ON CONFLICT (source_key) DO NOTHING",
    )
    .bind(&source_key)
    .bind(&input.source_key)
    .bind(input.source_kind.code())
    .execute(&mut *conn)
    .await?;
    let source: Uuid = sqlx::query_scalar("SELECT id FROM sources WHERE source_key = $1")
        .bind(&source_key)
        .fetch_one(&mut *conn)
        .await?;
    if let Some(existing) = replay(conn, source, &input.record_key, &hash).await? {
        return Ok(existing);
    }

    sqlx::query(
        "INSERT INTO retailers (retailer_key) VALUES ($1) ON CONFLICT (retailer_key) DO NOTHING",
    )
    .bind(&input.retailer_key)
    .execute(&mut *conn)
    .await?;
    let retailer: Uuid = sqlx::query_scalar("SELECT id FROM retailers WHERE retailer_key = $1")
        .bind(&input.retailer_key)
        .fetch_one(&mut *conn)
        .await?;
    sqlx::query(
        "INSERT INTO retailer_listings (retailer_id, market, listing_key)
         VALUES ($1, $2, $3) ON CONFLICT (retailer_id, market, listing_key) DO NOTHING",
    )
    .bind(retailer)
    .bind(input.market.code())
    .bind(&input.listing_key)
    .execute(&mut *conn)
    .await?;
    let listing: Uuid = sqlx::query_scalar(
        "SELECT id FROM retailer_listings
         WHERE retailer_id = $1 AND market = $2 AND listing_key = $3 FOR NO KEY UPDATE",
    )
    .bind(retailer)
    .bind(input.market.code())
    .bind(&input.listing_key)
    .fetch_one(&mut *conn)
    .await?;
    let canonical = input.gtin.as_ref().map(|gtin| gtin.canonical());
    let mapping = match canonical {
        Some(gtin) => map_listing(conn, listing, gtin, input.net_quantity).await?,
        None => Mapping::Unresolved,
    };
    let (state, item) = mapping.fields();
    let (scope, location) = input.location.storage_key();
    let inserted = sqlx::query_as(
        "INSERT INTO price_observations (
             listing_id, source_id, source_kind, source_record_key, input_hash, reported_gtin,
             canonical_gtin, mapping_state, trade_item_id, pack_count, each_amount, each_unit,
             location_scope, location_key, observed_at, currency, price_kind, amount_paise, availability, promotions
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20)
         ON CONFLICT (source_id, source_record_key) DO NOTHING
         RETURNING id, listing_id, trade_item_id, mapping_state, false AS replayed",
    ).bind(listing).bind(source).bind(input.source_kind.code()).bind(&input.record_key)
        .bind(hash.as_slice()).bind(input.gtin.as_ref().map(|gtin| gtin.original()))
        .bind(canonical).bind(state).bind(item)
        .bind(input.net_quantity.map(|pack| i64::from(pack.count.get())))
        .bind(input.net_quantity.map(|pack| pack.each.amount.as_decimal()))
        .bind(input.net_quantity.map(|pack| pack.each.unit.symbol()))
        .bind(scope).bind(location).bind(input.observed_at).bind(input.currency.code())
        .bind(input.kind.code()).bind(i64::from(input.amount_paise))
        .bind(input.availability.map(|value| value.code())).bind(json!(input.promotions))
        .fetch_optional(&mut *conn).await?;
    if let Some(recorded) = inserted {
        Ok(recorded)
    } else {
        // A racing write won the source record. Leave this transaction's listing claims uncommitted.
        replay(conn, source, &input.record_key, &hash)
            .await?
            .ok_or(PriceWriteError::RecordConflict)
    }
}

#[derive(Debug, Error)]
pub enum ReceiptError {
    #[error("receipt source must wait 60 seconds between import attempts")]
    Throttled,
    #[error("receipt source was registered with a different rights reference")]
    RightsConflict,
    #[error("receipt import database operation failed")]
    Database(#[from] sqlx::Error),
    #[error("receipt batch rolled back due to a conflicting price record")]
    RecordConflict,
}

pub async fn receipt_status(
    pool: &PgPool,
    source: &str,
) -> Result<Option<serde_json::Value>, sqlx::Error> {
    sqlx::query_scalar("SELECT jsonb_build_object('rights_ref', rights_ref, 'last_attempt_at', attempted_at,
        'last_success_at', succeeded_at, 'last_error', last_error) FROM receipt_imports WHERE source_key = $1")
        .bind(source).fetch_optional(pool).await
}

pub async fn import_receipts(
    pool: &PgPool,
    source: &str,
    rights_ref: &str,
    hash: &[u8; 32],
    records: &[PriceObservation],
) -> Result<usize, ReceiptError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET LOCAL statement_timeout = '3s'")
        .execute(&mut *tx)
        .await?;
    let (rights, cached, ready): (String, bool, bool) = sqlx::query_as(
        "INSERT INTO receipt_imports AS s (source_key, rights_ref, attempted_at)
         VALUES ($1, $2, '-infinity')
         ON CONFLICT (source_key) DO UPDATE SET source_key = EXCLUDED.source_key
         RETURNING rights_ref, COALESCE(batch_hash = $3, false),
             attempted_at + interval '60 seconds' <= statement_timestamp()",
    )
    .bind(source)
    .bind(rights_ref)
    .bind(hash.as_slice())
    .fetch_one(&mut *tx)
    .await?;
    if rights != rights_ref {
        return Err(ReceiptError::RightsConflict);
    }
    if cached {
        return Ok(0);
    }
    if !ready {
        return Err(ReceiptError::Throttled);
    }
    let mut batch = tx.begin().await?;
    let mut recorded = 0;
    let mut failure = None;
    for price in records {
        let mut row = batch.begin().await?;
        match record_price_in(&mut row, price).await {
            Ok(value) if !value.replayed => {
                row.commit().await?;
                recorded += 1;
            }
            Ok(_) => row.rollback().await?,
            Err(error) => {
                row.rollback().await?;
                failure = Some(error);
                break;
            }
        }
    }
    if let Some(error) = failure {
        batch.rollback().await?;
        let code = match error {
            PriceWriteError::RecordConflict => "record_conflict",
            PriceWriteError::Database(_) => "database_failure",
        };
        sqlx::query("UPDATE receipt_imports SET attempted_at = clock_timestamp(), last_error = $2 WHERE source_key = $1")
            .bind(source).bind(code).execute(&mut *tx).await?;
        tx.commit().await?;
        return Err(match error {
            PriceWriteError::RecordConflict => ReceiptError::RecordConflict,
            PriceWriteError::Database(error) => ReceiptError::Database(error),
        });
    }
    batch.commit().await?;
    sqlx::query(
        "UPDATE receipt_imports SET attempted_at = clock_timestamp(), succeeded_at = clock_timestamp(),
             last_error = NULL, batch_hash = $2 WHERE source_key = $1",
    ).bind(source).bind(hash.as_slice()).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(recorded)
}

async fn replay(
    conn: &mut PgConnection,
    source: Uuid,
    key: &str,
    hash: &[u8; 32],
) -> Result<Option<RecordedPrice>, PriceWriteError> {
    let existing = sqlx::query_as::<_, (Uuid, Uuid, Option<Uuid>, String, Vec<u8>)>(
        "SELECT id, listing_id, trade_item_id, mapping_state, input_hash FROM price_observations
         WHERE source_id = $1 AND source_record_key = $2",
    )
    .bind(source)
    .bind(key)
    .fetch_optional(conn)
    .await?;
    existing
        .map(
            |(id, listing_id, trade_item_id, mapping_state, stored_hash)| {
                if stored_hash != *hash {
                    return Err(PriceWriteError::RecordConflict);
                }
                Ok(RecordedPrice {
                    id,
                    listing_id,
                    trade_item_id,
                    mapping_state,
                    replayed: true,
                })
            },
        )
        .transpose()
}

async fn map_listing(
    conn: &mut PgConnection,
    listing: Uuid,
    canonical_gtin: &str,
    pack: Option<PackQuantity>,
) -> Result<Mapping, sqlx::Error> {
    sqlx::query(
        "INSERT INTO listing_mappings (listing_id, canonical_gtin) VALUES ($1, $2)
         ON CONFLICT (listing_id, canonical_gtin) DO NOTHING",
    )
    .bind(listing)
    .bind(canonical_gtin)
    .execute(&mut *conn)
    .await?;
    let competing: bool = sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT FROM price_observations p JOIN sources s ON s.id = p.source_id AND s.publication_hold_reason IS NULL
            WHERE p.listing_id = $1 AND (p.mapping_state = 'incompatible_pack' OR p.canonical_gtin <> $2)
        )",
    )
    .bind(listing)
    .bind(canonical_gtin)
    .fetch_one(&mut *conn)
    .await?;
    if competing {
        return Ok(Mapping::Ambiguous);
    }
    lock_gtin(conn, canonical_gtin).await?;
    let item = match published_gtin(&mut *conn, canonical_gtin).await? {
        PublishedGtin::Missing => return Ok(Mapping::Unresolved),
        PublishedGtin::Ambiguous => return Ok(Mapping::Ambiguous),
        PublishedGtin::Item(item) => item,
    };
    if let Some(pack) = pack {
        let expected = sqlx::query_as::<_, (i64, Decimal, String)>(
            "SELECT pack_count, each_amount, each_unit FROM trade_items WHERE id = $1",
        )
        .bind(item)
        .fetch_one(conn)
        .await?;
        if expected.0 != i64::from(pack.count.get())
            || expected.1 != pack.each.amount.as_decimal()
            || expected.2 != pack.each.unit.symbol()
        {
            return Ok(Mapping::IncompatiblePack);
        }
    }
    Ok(Mapping::Exact(item))
}
