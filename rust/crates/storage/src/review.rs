use std::num::NonZeroU32;

use labeldiff_domain::{Market, PackQuantity, Quantity, TradeItemIdentity};
use serde_json::Value;
use sqlx::{
    PgConnection, PgExecutor, PgPool,
    types::{Decimal, Uuid},
};
use thiserror::Error;

use crate::identity::lock_gtin;

#[derive(Debug, Error)]
pub enum ReviewError {
    #[error("review task does not exist")]
    NotFound,
    #[error("the decision conflicts with the current review state")]
    StateConflict,
    #[error("inherited label claims require previously accepted evidence")]
    UnacceptedClaims,
    #[error("the source has a publication hold")]
    SourceRightsPending,
    #[error("destination item does not match the conflicting identity")]
    IncompatibleTarget,
    #[error("review database operation failed")]
    Database(#[from] sqlx::Error),
}

#[derive(Clone, Copy)]
pub enum ObservationDecision {
    Accept,
    Reject,
    FlagPartial,
    Correct { replaces_observation_id: Uuid },
}

impl ObservationDecision {
    fn fields(self) -> (&'static str, Option<Uuid>) {
        match self {
            Self::Accept => ("accept", None),
            Self::Reject => ("reject", None),
            Self::FlagPartial => ("flag_partial", None),
            Self::Correct {
                replaces_observation_id,
            } => ("correct", Some(replaces_observation_id)),
        }
    }
}

#[derive(Clone, Copy)]
pub enum IdentityDecision {
    Dismiss,
    Reassign { target_trade_item_id: Uuid },
    Undo,
}

impl IdentityDecision {
    fn code(self) -> &'static str {
        match self {
            Self::Dismiss => "dismiss",
            Self::Reassign { .. } => "reassign",
            Self::Undo => "undo",
        }
    }
}

#[derive(sqlx::FromRow)]
pub struct PendingReview {
    pub id: Uuid,
    pub kind: String,
    pub details: Value,
}

pub async fn pending_reviews(
    pool: &PgPool,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<PendingReview>, ReviewError> {
    let rows = sqlx::query_as(
        "WITH page AS (
             SELECT id, 'observation' AS kind FROM observations o
             WHERE ($1 IS NULL OR id > $1)
               AND NOT EXISTS (SELECT FROM withdrawn_contributions w WHERE w.observation_id = o.id)
               AND NOT EXISTS (
                 SELECT FROM observation_reviews r WHERE r.observation_id = o.id
             )
             UNION ALL
             SELECT id, 'identity_conflict' FROM open_identity_conflicts WHERE $1 IS NULL OR id > $1
             ORDER BY id LIMIT $2
         )
         SELECT p.id, p.kind, CASE p.kind WHEN 'observation' THEN jsonb_build_object(
             'trade_item_id', o.trade_item_id, 'source', s.name, 'source_kind', o.source_kind,
             'raw_record_ref', o.raw_record_ref, 'version_id', v.id, 'snapshot', v.snapshot,
             'flagged_partial', EXISTS(SELECT FROM observation_review_flags f WHERE f.observation_id = o.id),
             'observed_on', o.observed_on, 'observed_at', o.observed_at,
             'claims', COALESCE((SELECT jsonb_object_agg(f.field, f.raw_value)
                                 FROM field_claims f WHERE f.observation_id = o.id), '{}'::jsonb),
             'evidence', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                 'asset_ref', e.asset_ref, 'media_type', e.media_type, 'rights', e.rights) ORDER BY e.asset_ref)
                 FROM evidence_assets e WHERE e.observation_id = o.id), '[]'::jsonb)
         ) ELSE jsonb_build_object(
             'gtin', c.canonical_value, 'trade_item_id', c.disputed_item_id, 'source', s.name,
             'brand', c.claimed_brand, 'family', c.claimed_family, 'variant', c.claimed_variant,
             'market', c.claimed_market, 'pack_count', c.claimed_pack_count,
             'each_amount', c.claimed_each_amount::text, 'each_unit', c.claimed_each_unit
         ) END AS details
         FROM page p
         LEFT JOIN observations o ON p.kind = 'observation' AND o.id = p.id
         LEFT JOIN observation_versions ov ON ov.observation_id = o.id
         LEFT JOIN label_versions v ON v.id = ov.label_version_id
         LEFT JOIN open_identity_conflicts c ON p.kind = 'identity_conflict' AND c.id = p.id
         JOIN sources s ON s.id = COALESCE(o.source_id, c.source_id)
         ORDER BY p.id",
    ).bind(after).bind(limit).fetch_all(pool).await?;
    Ok(rows)
}

pub async fn review_observation(
    pool: &PgPool,
    observation: Uuid,
    reviewer: &str,
    reason: &str,
    decision: ObservationDecision,
) -> Result<Uuid, ReviewError> {
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
        .await?;
    let (item, version, held) = sqlx::query_as::<_, (Uuid, Option<Uuid>, bool)>(
        "SELECT t.id, ov.label_version_id, s.publication_hold_reason IS NOT NULL FROM observations o
         JOIN trade_items t ON t.id = o.trade_item_id
         JOIN sources s ON s.id = o.source_id
         LEFT JOIN observation_versions ov ON ov.observation_id = o.id
         WHERE o.id = $1 AND NOT EXISTS (SELECT FROM withdrawn_contributions w WHERE w.observation_id = o.id)
         FOR NO KEY UPDATE OF t",
    )
    .bind(observation)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ReviewError::NotFound)?;
    if held
        && matches!(
            decision,
            ObservationDecision::Accept | ObservationDecision::Correct { .. }
        )
    {
        return Err(ReviewError::SourceRightsPending);
    }
    let (action, replaces) = decision.fields();
    let existing = sqlx::query_as::<_, (Uuid, String, String, String, Option<Uuid>)>(
        "SELECT id, action, reviewer, reason, replaces_observation_id FROM observation_reviews WHERE observation_id = $1",
    ).bind(observation).fetch_optional(&mut *tx).await?;
    if let Some((id, stored_action, stored_reviewer, stored_reason, stored_replaces)) = existing {
        if stored_action == action
            && stored_reviewer == reviewer
            && stored_reason == reason
            && stored_replaces == replaces
        {
            tx.commit().await?;
            return Ok(id);
        }
        return Err(ReviewError::StateConflict);
    }

    if matches!(decision, ObservationDecision::FlagPartial) {
        let id = sqlx::query_scalar(
            "WITH inserted AS (
                 INSERT INTO observation_review_flags (observation_id, reviewer, reason)
                 VALUES ($1, $2, $3) ON CONFLICT (observation_id) DO NOTHING RETURNING id
             )
             SELECT id FROM inserted UNION ALL SELECT id FROM observation_review_flags
             WHERE observation_id = $1 AND reviewer = $2 AND reason = $3",
        )
        .bind(observation)
        .bind(reviewer)
        .bind(reason)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ReviewError::StateConflict)?;
        tx.commit().await?;
        return Ok(id);
    }

    if !matches!(decision, ObservationDecision::Reject) {
        let version = version.ok_or(ReviewError::StateConflict)?;
        let unaccepted: bool = sqlx::query_scalar(
            "SELECT EXISTS (
                 SELECT FROM version_claim_links l JOIN field_claims f ON f.id = l.claim_id
                 WHERE l.observation_id = $1 AND f.observation_id <> $1 AND NOT EXISTS (
                     SELECT FROM observation_reviews r JOIN observations o ON o.id = r.observation_id
                     JOIN sources s ON s.id = o.source_id
                     WHERE r.observation_id = f.observation_id AND r.action IN ('accept', 'correct')
                       AND s.publication_hold_reason IS NULL
                 )
             )",
        ).bind(observation).fetch_one(&mut *tx).await?;
        if unaccepted {
            return Err(ReviewError::UnacceptedClaims);
        }
        if let Some(previous) = replaces {
            let can_replace: bool = sqlx::query_scalar(
                "SELECT EXISTS (
                     SELECT FROM observation_reviews r JOIN observation_versions ov ON ov.observation_id = r.observation_id
                     WHERE r.observation_id = $1 AND r.trade_item_id = $2 AND ov.label_version_id <> $3
                       AND r.action IN ('accept', 'correct') AND NOT EXISTS (
                           SELECT FROM observation_reviews correction WHERE correction.replaces_observation_id = r.observation_id
                       )
                       AND NOT EXISTS (
                           SELECT FROM contributions c JOIN observation_versions base ON base.observation_id = c.reference_observation_id
                           WHERE c.observation_id = $4 AND base.label_version_id <> ov.label_version_id
                       )
                 )",
            ).bind(previous).bind(item).bind(version).bind(observation).fetch_one(&mut *tx).await?;
            if !can_replace {
                return Err(ReviewError::StateConflict);
            }
        }
    }

    let id = sqlx::query_scalar(
        "INSERT INTO observation_reviews (observation_id, trade_item_id, action, reviewer, reason, replaces_observation_id)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    ).bind(observation).bind(item).bind(action).bind(reviewer).bind(reason).bind(replaces)
        .fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(id)
}

#[derive(sqlx::FromRow)]
struct Conflict {
    canonical_value: String,
    disputed_item_id: Uuid,
    source_id: Uuid,
    source_rights_pending: bool,
    submitted_gtin: String,
    claimed_brand: String,
    claimed_family: String,
    claimed_variant: String,
    claimed_pack_count: i64,
    claimed_each_amount: Decimal,
    claimed_each_unit: String,
}

async fn load_conflict<'e>(
    executor: impl PgExecutor<'e>,
    id: Uuid,
) -> Result<Conflict, ReviewError> {
    sqlx::query_as::<_, Conflict>(
        "SELECT i.canonical_value, i.trade_item_id AS disputed_item_id, c.source_id, c.submitted_gtin,
                c.claimed_brand, c.claimed_family, c.claimed_variant, c.claimed_pack_count,
                c.claimed_each_amount, c.claimed_each_unit, s.publication_hold_reason IS NOT NULL AS source_rights_pending
         FROM identity_conflicts c JOIN identifiers i ON i.id = c.identifier_id
         JOIN sources s ON s.id = c.source_id
         WHERE c.id = $1 AND i.namespace = 'gtin' AND i.scope = ''",
    ).bind(id).fetch_optional(executor).await?.ok_or(ReviewError::NotFound)
}

impl Conflict {
    fn identity(&self) -> Result<TradeItemIdentity, ReviewError> {
        let error = || ReviewError::IncompatibleTarget;
        let count = u32::try_from(self.claimed_pack_count)
            .ok()
            .and_then(NonZeroU32::new)
            .ok_or_else(error)?;
        TradeItemIdentity {
            brand: self.claimed_brand.clone(),
            family: self.claimed_family.clone(),
            variant: self.claimed_variant.clone(),
            market: Market::India,
            pack: PackQuantity {
                count,
                each: Quantity {
                    amount: self.claimed_each_amount.try_into().map_err(|_| error())?,
                    unit: self.claimed_each_unit.parse().map_err(|_| error())?,
                },
            },
        }
        .canonicalize()
        .map_err(|_| error())
    }
}

#[derive(sqlx::FromRow)]
struct IdentityReview {
    id: Uuid,
    action: String,
    reviewer: String,
    reason: String,
    previous_identifier_id: Option<Uuid>,
    next_identifier_id: Option<Uuid>,
    next_item: Option<Uuid>,
}

pub async fn review_identity(
    pool: &PgPool,
    conflict_id: Uuid,
    reviewer: &str,
    reason: &str,
    decision: IdentityDecision,
) -> Result<Uuid, ReviewError> {
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
        .await?;
    let conflict = load_conflict(&mut *tx, conflict_id).await?;
    if conflict.source_rights_pending && matches!(decision, IdentityDecision::Reassign { .. }) {
        return Err(ReviewError::SourceRightsPending);
    }
    lock_gtin(&mut tx, &conflict.canonical_value).await?;
    let latest = sqlx::query_as::<_, IdentityReview>(
        "SELECT r.id, r.action, r.reviewer, r.reason, r.previous_identifier_id, r.next_identifier_id,
                i.trade_item_id AS next_item
         FROM identity_reviews r LEFT JOIN identifiers i ON i.id = r.next_identifier_id
         WHERE r.conflict_id = $1 ORDER BY r.sequence DESC LIMIT 1",
    ).bind(conflict_id).fetch_optional(&mut *tx).await?;
    if let Some(prior) = &latest
        && prior.action == decision.code()
        && prior.reviewer == reviewer
        && prior.reason == reason
        && match decision {
            IdentityDecision::Reassign {
                target_trade_item_id,
            } => prior.next_item == Some(target_trade_item_id),
            _ => true,
        }
    {
        tx.commit().await?;
        return Ok(prior.id);
    }

    let (previous, next, reverses) =
        match decision {
            IdentityDecision::Dismiss if review_is_open(latest.as_ref()) => (None, None, None),
            IdentityDecision::Reassign {
                target_trade_item_id,
            } if review_is_open(latest.as_ref()) => {
                let (id, item) = active_identifier(&mut tx, &conflict.canonical_value).await?;
                if item != conflict.disputed_item_id || target_trade_item_id == item {
                    return Err(ReviewError::StateConflict);
                }
                require_compatible_target(&mut tx, target_trade_item_id, &conflict).await?;
                let next = replace_identifier(
                    &mut tx,
                    id,
                    target_trade_item_id,
                    conflict.source_id,
                    &conflict.canonical_value,
                    &conflict.submitted_gtin,
                )
                .await?;
                (Some(id), Some(next), None)
            }
            IdentityDecision::Undo => {
                let prior = latest
                    .filter(|prior| prior.action == "reassign")
                    .ok_or(ReviewError::StateConflict)?;
                let (current, _) = active_identifier(&mut tx, &conflict.canonical_value).await?;
                if prior.next_identifier_id != Some(current) {
                    return Err(ReviewError::StateConflict);
                }
                let (item, source, original) = sqlx::query_as::<_, (Uuid, Uuid, String)>(
                "SELECT trade_item_id, source_id, original_value FROM identifiers WHERE id = $1",
            ).bind(prior.previous_identifier_id).fetch_one(&mut *tx).await?;
                let next = replace_identifier(
                    &mut tx,
                    current,
                    item,
                    source,
                    &conflict.canonical_value,
                    &original,
                )
                .await?;
                (Some(current), Some(next), Some(prior.id))
            }
            _ => return Err(ReviewError::StateConflict),
        };

    let id = sqlx::query_scalar(
        "INSERT INTO identity_reviews (conflict_id, action, reviewer, reason, previous_identifier_id, next_identifier_id, reverses_review_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    ).bind(conflict_id).bind(decision.code()).bind(reviewer).bind(reason).bind(previous).bind(next).bind(reverses)
        .fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(id)
}

fn review_is_open(latest: Option<&IdentityReview>) -> bool {
    latest.is_none_or(|review| review.action == "undo")
}

async fn active_identifier(
    conn: &mut PgConnection,
    canonical_gtin: &str,
) -> Result<(Uuid, Uuid), ReviewError> {
    sqlx::query_as(
        "SELECT id, trade_item_id FROM identifiers WHERE namespace = 'gtin' AND scope = ''
          AND canonical_value = $1 AND retired_at IS NULL FOR UPDATE",
    )
    .bind(canonical_gtin)
    .fetch_optional(conn)
    .await?
    .ok_or(ReviewError::StateConflict)
}

async fn require_compatible_target(
    conn: &mut PgConnection,
    item: Uuid,
    conflict: &Conflict,
) -> Result<(), ReviewError> {
    let identity = conflict.identity()?;
    let compatible: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT FROM trade_items t JOIN variants v ON v.id = t.variant_id
             JOIN families f ON f.id = v.family_id JOIN brands b ON b.id = f.brand_id
             WHERE t.id = $1 AND b.name_key = $2 AND f.name_key = $3 AND v.name_key = $4
             AND t.market = $5 AND t.pack_count = $6 AND t.each_amount = $7 AND t.each_unit = $8
         )",
    )
    .bind(item)
    .bind(&identity.brand)
    .bind(&identity.family)
    .bind(&identity.variant)
    .bind(identity.market.code())
    .bind(i64::from(identity.pack.count.get()))
    .bind(identity.pack.each.amount.as_decimal())
    .bind(identity.pack.each.unit.symbol())
    .fetch_one(conn)
    .await?;
    if compatible {
        Ok(())
    } else {
        Err(ReviewError::IncompatibleTarget)
    }
}

async fn replace_identifier(
    conn: &mut PgConnection,
    active: Uuid,
    target: Uuid,
    source: Uuid,
    canonical: &str,
    submitted: &str,
) -> Result<Uuid, ReviewError> {
    sqlx::query("UPDATE identifiers SET retired_at = CURRENT_TIMESTAMP WHERE id = $1")
        .bind(active)
        .execute(&mut *conn)
        .await?;
    let next = sqlx::query_scalar(
        "INSERT INTO identifiers (trade_item_id, source_id, namespace, canonical_value, original_value)
         VALUES ($1, $2, 'gtin', $3, $4) RETURNING id",
    ).bind(target).bind(source).bind(canonical).bind(submitted).fetch_one(conn).await?;
    Ok(next)
}

pub async fn recent_conflict_reviews(pool: &PgPool) -> Result<Value, ReviewError> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(jsonb_agg(to_jsonb(recent) ORDER BY decided_at DESC, id DESC), '[]'::jsonb)
         FROM (SELECT r.conflict_id AS id, i.canonical_value AS gtin, r.action, r.decided_at
               FROM identity_reviews r JOIN identity_conflicts c ON c.id = r.conflict_id
               JOIN identifiers i ON i.id = c.identifier_id
               WHERE r.sequence = (SELECT max(sequence) FROM identity_reviews WHERE conflict_id = c.id)
                 AND r.action <> 'undo' ORDER BY r.decided_at DESC, r.id DESC LIMIT 20) recent",
    ).fetch_one(pool).await?)
}

pub async fn conflict_details(
    pool: &PgPool,
    conflict: Uuid,
    query: &str,
) -> Result<Value, ReviewError> {
    let details = sqlx::query_scalar::<_, Value>(
        "SELECT jsonb_build_object('id', c.id, 'gtin', original.canonical_value,
             'source', s.name, 'publication_hold', s.publication_hold_reason,
             'proposed', jsonb_build_object('brand', c.claimed_brand, 'family', c.claimed_family,
                'variant', c.claimed_variant, 'market', c.claimed_market, 'pack_count', c.claimed_pack_count,
                'each_amount', c.claimed_each_amount::text, 'each_unit', c.claimed_each_unit),
             'current', (SELECT jsonb_build_object('id', t.id, 'brand', b.name, 'family', f.name,
                'variant', v.name, 'market', t.market, 'pack_count', t.pack_count,
                'each_amount', t.each_amount::text, 'each_unit', t.each_unit)
                FROM trade_items t JOIN variants v ON v.id = t.variant_id JOIN families f ON f.id = v.family_id
                JOIN brands b ON b.id = f.brand_id WHERE t.id = active.trade_item_id),
             'history', COALESCE((SELECT jsonb_agg(to_jsonb(h) ORDER BY sequence DESC) FROM (
                SELECT r.id, r.sequence, r.action, r.reviewer, r.reason, r.decided_at,
                       prior.trade_item_id AS from_item, next.trade_item_id AS to_item
                FROM identity_reviews r LEFT JOIN identifiers prior ON prior.id = r.previous_identifier_id
                LEFT JOIN identifiers next ON next.id = r.next_identifier_id
                WHERE r.conflict_id = c.id ORDER BY r.sequence DESC LIMIT 100) h), '[]'::jsonb),
             'open', EXISTS(SELECT FROM open_identity_conflicts p WHERE p.id = c.id),
             'can_undo', COALESCE(last_review.action = 'reassign' AND last_review.next_identifier_id = active.id, false))
         FROM identity_conflicts c JOIN identifiers original ON original.id = c.identifier_id
         JOIN sources s ON s.id = c.source_id
         LEFT JOIN identifiers active ON active.namespace = original.namespace AND active.scope = original.scope
             AND active.canonical_value = original.canonical_value AND active.retired_at IS NULL
         LEFT JOIN LATERAL (SELECT action, next_identifier_id FROM identity_reviews
             WHERE conflict_id = c.id ORDER BY sequence DESC LIMIT 1) last_review ON true
         WHERE c.id = $1 AND original.namespace = 'gtin' AND original.scope = ''",
    ).bind(conflict).fetch_optional(pool).await?.ok_or(ReviewError::NotFound)?;

    // The same normalization and compatibility rules are enforced again when a reviewer links a barcode.
    let candidate_claim = load_conflict(pool, conflict).await?;
    let identity = candidate_claim.identity()?;
    let candidates = sqlx::query_scalar::<_, Value>(
        "SELECT COALESCE(jsonb_agg(to_jsonb(candidate) ORDER BY compatible DESC, id), '[]'::jsonb)
         FROM (SELECT t.id, b.name AS brand, f.name AS family, v.name AS variant, t.market, t.pack_count,
                      t.each_amount::text AS each_amount, t.each_unit,
                      b.name_key = $3 AND f.name_key = $4 AND v.name_key = $5 AND t.market = $6
                      AND t.pack_count = $7 AND t.each_amount = $8 AND t.each_unit = $9 AS compatible
               FROM trade_items t JOIN variants v ON v.id = t.variant_id JOIN families f ON f.id = v.family_id
               JOIN brands b ON b.id = f.brand_id WHERE t.id <> $1
                 AND ($2 = '' AND b.name_key = $3 OR $2 <> '' AND strpos(b.name_key || ' ' || f.name_key || ' ' || v.name_key, $2) > 0)
               ORDER BY compatible DESC, t.id LIMIT 20) candidate",
    ).bind(candidate_claim.disputed_item_id).bind(query).bind(&identity.brand).bind(&identity.family)
        .bind(&identity.variant).bind(identity.market.code()).bind(i64::from(identity.pack.count.get()))
        .bind(identity.pack.each.amount.as_decimal()).bind(identity.pack.each.unit.symbol())
        .fetch_one(pool).await?;
    let mut result = details;
    result["candidates"] = candidates;
    Ok(result)
}
