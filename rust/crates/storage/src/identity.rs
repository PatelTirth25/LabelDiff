use std::num::NonZeroU32;

use labeldiff_domain::{
    DomainError, Gtin, IdentityConflictId, Market, PackQuantity, Quantity, TradeItemId,
    TradeItemIdentity,
};
use sqlx::{
    PgConnection, PgPool, Postgres, Transaction,
    types::{Decimal, Uuid},
};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityResolution {
    Created(TradeItemId),
    Matched(TradeItemId),
    Conflict(IdentityConflictId),
}

#[derive(Debug, Error)]
pub enum ResolveIdentityError {
    #[error(transparent)]
    InvalidIdentity(#[from] DomainError),
    #[error("identity source is not registered")]
    UnknownSource,
    #[error("stored trade item has invalid identity attributes")]
    InvalidStoredIdentity,
    #[error("identity database operation failed")]
    Database(#[from] sqlx::Error),
}

/// Resolve a validated GTIN with a registered source and complete identity attributes.
pub async fn resolve_gtin(
    pool: &PgPool,
    source_key: &str,
    gtin: &Gtin,
    claimed: &TradeItemIdentity,
) -> Result<IdentityResolution, ResolveIdentityError> {
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
        .await?;
    let source_id =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM sources WHERE source_key = $1 FOR KEY SHARE")
            .bind(source_key)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ResolveIdentityError::UnknownSource)?;

    let resolution = resolve_gtin_in(&mut tx, source_id, gtin, claimed).await?;
    tx.commit().await?;
    Ok(resolution)
}

pub(crate) async fn resolve_gtin_in(
    tx: &mut Transaction<'_, Postgres>,
    source_id: Uuid,
    gtin: &Gtin,
    claimed: &TradeItemIdentity,
) -> Result<IdentityResolution, ResolveIdentityError> {
    let key = claimed.canonicalize()?;

    lock_gtin(tx, gtin.canonical()).await?;

    // This statement gets a fresh snapshot after a competing transaction releases the lock.
    let existing = sqlx::query_as::<_, ExistingMapping>(
        "SELECT i.id AS identifier_id, t.id AS trade_item_id, b.name_key AS brand,
                f.name_key AS family, v.name_key AS variant, t.market, t.pack_count,
                t.each_amount, t.each_unit
         FROM identifiers i
         JOIN trade_items t ON t.id = i.trade_item_id
         JOIN variants v ON v.id = t.variant_id
         JOIN families f ON f.id = v.family_id
         JOIN brands b ON b.id = f.brand_id
         WHERE i.namespace = 'gtin' AND i.scope = '' AND i.canonical_value = $1
               AND i.retired_at IS NULL
         FOR SHARE OF i",
    )
    .bind(gtin.canonical())
    .fetch_optional(&mut **tx)
    .await?;

    let resolution = if let Some(existing) = existing {
        let (identifier, item) = (existing.identifier_id, existing.trade_item_id);
        if existing.into_identity()? == key {
            IdentityResolution::Matched(item.into())
        } else {
            let conflict = queue_conflict(tx, identifier, source_id, gtin, claimed).await?;
            IdentityResolution::Conflict(conflict)
        }
    } else {
        let item = create_item(tx, source_id, gtin, claimed, &key).await?;
        IdentityResolution::Created(item)
    };
    Ok(resolution)
}

pub(crate) async fn lock_gtin(
    conn: &mut PgConnection,
    canonical_gtin: &str,
) -> Result<(), sqlx::Error> {
    // A canonical 14-digit key fits in bigint, including when no mapping exists yet.
    sqlx::query("SELECT pg_advisory_xact_lock($1::text::bigint)")
        .bind(canonical_gtin)
        .execute(conn)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct ExistingMapping {
    identifier_id: Uuid,
    trade_item_id: Uuid,
    brand: String,
    family: String,
    variant: String,
    market: String,
    pack_count: i64,
    each_amount: Decimal,
    each_unit: String,
}

impl ExistingMapping {
    fn into_identity(self) -> Result<TradeItemIdentity, ResolveIdentityError> {
        let invalid = ResolveIdentityError::InvalidStoredIdentity;
        let market = match self.market.as_str() {
            "IN" => Market::India,
            _ => return Err(invalid),
        };
        Ok(TradeItemIdentity {
            brand: self.brand,
            family: self.family,
            variant: self.variant,
            market,
            pack: PackQuantity {
                count: NonZeroU32::try_from(u32::try_from(self.pack_count).map_err(|_| invalid)?)
                    .map_err(|_| ResolveIdentityError::InvalidStoredIdentity)?,
                each: Quantity {
                    amount: self
                        .each_amount
                        .try_into()
                        .map_err(|_| ResolveIdentityError::InvalidStoredIdentity)?,
                    unit: self
                        .each_unit
                        .parse()
                        .map_err(|_| ResolveIdentityError::InvalidStoredIdentity)?,
                },
            },
        })
    }
}

async fn create_item(
    conn: &mut PgConnection,
    source_id: Uuid,
    gtin: &Gtin,
    claimed: &TradeItemIdentity,
    key: &TradeItemIdentity,
) -> Result<TradeItemId, sqlx::Error> {
    // On a name-key collision, retain the established display name and reuse the row ID.
    let brand = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO brands (name, name_key) VALUES ($1, $2)
         ON CONFLICT (name_key) DO UPDATE SET name_key = EXCLUDED.name_key RETURNING id",
    )
    .bind(claimed.brand.trim())
    .bind(&key.brand)
    .fetch_one(&mut *conn)
    .await?;
    let family = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO families (brand_id, name, name_key) VALUES ($1, $2, $3)
         ON CONFLICT (brand_id, name_key) DO UPDATE SET name_key = EXCLUDED.name_key RETURNING id",
    )
    .bind(brand)
    .bind(claimed.family.trim())
    .bind(&key.family)
    .fetch_one(&mut *conn)
    .await?;
    let variant = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO variants (family_id, name, name_key) VALUES ($1, $2, $3)
         ON CONFLICT (family_id, name_key) DO UPDATE SET name_key = EXCLUDED.name_key RETURNING id",
    )
    .bind(family)
    .bind(claimed.variant.trim())
    .bind(&key.variant)
    .fetch_one(&mut *conn)
    .await?;
    let item = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO trade_items (variant_id, market, pack_count, each_amount, each_unit)
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(variant)
    .bind(key.market.code())
    .bind(i64::from(key.pack.count.get()))
    .bind(key.pack.each.amount.as_decimal())
    .bind(key.pack.each.unit.symbol())
    .fetch_one(&mut *conn)
    .await?;
    sqlx::query(
        "INSERT INTO identifiers (trade_item_id, source_id, namespace, canonical_value, original_value)
         VALUES ($1, $2, 'gtin', $3, $4)",
    )
    .bind(item)
    .bind(source_id)
    .bind(gtin.canonical())
    .bind(gtin.original())
    .execute(&mut *conn)
    .await?;
    Ok(item.into())
}

async fn queue_conflict(
    conn: &mut PgConnection,
    identifier: Uuid,
    source_id: Uuid,
    gtin: &Gtin,
    claimed: &TradeItemIdentity,
) -> Result<IdentityConflictId, sqlx::Error> {
    // Reuse an open claim if undo restored the same item under a new identifier row.
    let id = sqlx::query_scalar::<_, Uuid>(
        "WITH queued AS (
             SELECT c.id FROM identifiers active
             JOIN identifiers original ON original.namespace = 'gtin' AND original.scope = ''
               AND original.canonical_value = active.canonical_value AND original.trade_item_id = active.trade_item_id
             JOIN identity_conflicts c ON c.identifier_id = original.id
             WHERE active.id = $1 AND (original.id = active.id OR EXISTS (
                 SELECT FROM open_identity_conflicts pending WHERE pending.id = c.id
                   AND pending.canonical_value = active.canonical_value AND pending.disputed_item_id = active.trade_item_id
             )) AND c.source_id = $2 AND c.submitted_gtin = $3
               AND c.claimed_brand = $4 AND c.claimed_family = $5 AND c.claimed_variant = $6
               AND c.claimed_market = $7 AND c.claimed_pack_count = $8
               AND c.claimed_each_amount = $9 AND c.claimed_each_unit = $10
             ORDER BY c.created_at, c.id LIMIT 1
         ), inserted AS (
             INSERT INTO identity_conflicts (
                 identifier_id, source_id, submitted_gtin, claimed_brand, claimed_family,
                 claimed_variant, claimed_market, claimed_pack_count, claimed_each_amount,
                 claimed_each_unit
             )
             SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9, $10 WHERE NOT EXISTS (SELECT FROM queued)
             RETURNING id
         )
         SELECT id FROM queued UNION ALL SELECT id FROM inserted",
    )
    .bind(identifier)
    .bind(source_id)
    .bind(gtin.original())
    .bind(&claimed.brand)
    .bind(&claimed.family)
    .bind(&claimed.variant)
    .bind(claimed.market.code())
    .bind(i64::from(claimed.pack.count.get()))
    .bind(claimed.pack.each.amount.as_decimal())
    .bind(claimed.pack.each.unit.symbol())
    .fetch_one(conn)
    .await?;
    Ok(id.into())
}
