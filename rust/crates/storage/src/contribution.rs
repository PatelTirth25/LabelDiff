use chrono::{DateTime, Utc};
use labeldiff_domain::{LabelClaims, LabelSnapshot, ProductCategory, TradeItemId};
use serde_json::Value;
use sqlx::{
    PgPool,
    types::{Json, Uuid},
};
use thiserror::Error;

use crate::{ObservationInput, RecordLabelError, append_observation, evidence, label};

#[derive(Debug, Error)]
pub enum ContributionError {
    #[error("the contribution or reviewed catalog item is unavailable")]
    NotFound,
    #[error("the submission key was already used with different data")]
    ReplayConflict,
    #[error("private evidence can only be attached to a pending contribution")]
    Closed,
    #[error("an image was already attached for the requested panel")]
    PanelOccupied,
    #[error("the reported size does not match this trade item")]
    PackMismatch,
    #[error("contribution database operation failed")]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    InvalidLabel(#[from] RecordLabelError),
}

pub async fn create_account(pool: &PgPool, key_hash: &[u8; 32]) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar("INSERT INTO consumer_accounts (key_hash) VALUES ($1) RETURNING id")
        .bind(key_hash.as_slice())
        .fetch_one(pool)
        .await
}

pub async fn account_for_key(
    pool: &PgPool,
    key_hash: &[u8; 32],
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM consumer_accounts WHERE key_hash = $1 AND deleted_at IS NULL",
    )
    .bind(key_hash.as_slice())
    .fetch_optional(pool)
    .await
}

pub async fn account_active(pool: &PgPool, owner: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM consumer_accounts WHERE id = $1 AND deleted_at IS NULL)",
    )
    .bind(owner)
    .fetch_one(pool)
    .await
}

pub async fn allow_auth_attempt(
    pool: &PgPool,
    action: &'static str,
    limit: i32,
) -> Result<bool, sqlx::Error> {
    let update = sqlx::query(
        "INSERT INTO consumer_auth_limits AS q (action, time_bucket, attempts)
         VALUES ($1, date_trunc('minute', statement_timestamp()), 1)
         ON CONFLICT (action) DO UPDATE SET time_bucket = EXCLUDED.time_bucket,
             attempts = CASE WHEN q.time_bucket = EXCLUDED.time_bucket THEN q.attempts + 1 ELSE 1 END
         WHERE q.time_bucket <> EXCLUDED.time_bucket OR q.attempts < $2",
    ).bind(action).bind(limit).execute(pool).await?;
    Ok(update.rows_affected() == 1)
}

pub async fn erase_account(pool: &PgPool, owner: Uuid) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT id FROM consumer_accounts WHERE id = $1 FOR UPDATE")
        .bind(owner)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE consumer_accounts SET deleted_at = clock_timestamp(), key_hash = NULL
                 WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(owner)
    .execute(&mut *tx)
    .await?;
    // Worker completion takes the job lock before the spec lock.
    sqlx::query(
        "DELETE FROM reevaluation_jobs j USING purchase_spec_versions v, purchase_specs s
                 WHERE j.spec_version_id = v.id AND v.spec_id = s.id AND s.owner_id = $1",
    )
    .bind(owner)
    .execute(&mut *tx)
    .await?;
    sqlx::query("SELECT id FROM purchase_specs WHERE owner_id = $1 ORDER BY id FOR UPDATE")
        .bind(owner)
        .execute(&mut *tx)
        .await?;
    for statement in [
        "DELETE FROM watchlist_items WHERE owner_id = $1",
        "DELETE FROM digest_settings WHERE owner_id = $1",
        "DELETE FROM digest_deliveries WHERE owner_id = $1",
        "DELETE FROM spec_proposal_quota WHERE scope = ($1::uuid)::text",
        "DELETE FROM spec_notifications n USING purchase_spec_versions v, purchase_specs s
         WHERE n.spec_version_id = v.id AND v.spec_id = s.id AND s.owner_id = $1",
        "DELETE FROM spec_freshness_schedule f USING purchase_spec_versions v, purchase_specs s
         WHERE f.spec_version_id = v.id AND v.spec_id = s.id AND s.owner_id = $1",
        "DELETE FROM match_results r USING match_evaluations e, purchase_spec_versions v, purchase_specs s
         WHERE r.evaluation_id = e.id AND e.spec_version_id = v.id AND v.spec_id = s.id AND s.owner_id = $1",
        "DELETE FROM match_evaluations e USING purchase_spec_versions v, purchase_specs s
         WHERE e.spec_version_id = v.id AND v.spec_id = s.id AND s.owner_id = $1",
        "DELETE FROM purchase_spec_versions v USING purchase_specs s WHERE v.spec_id = s.id AND s.owner_id = $1",
        "DELETE FROM purchase_specs WHERE owner_id = $1",
        "DELETE FROM contribution_images i USING contributions c
         WHERE i.observation_id = c.observation_id AND c.owner_id = $1",
    ] {
        sqlx::query(statement).bind(owner).execute(&mut *tx).await?;
    }
    sqlx::query(
        "WITH withdrawn AS (
            UPDATE contributions SET owner_id = NULL, notes = NULL, input_hash = NULL, submission_key = NULL
            WHERE owner_id = $1 RETURNING observation_id, trade_item_id
         )
         INSERT INTO catalog_outbox (event_type, source_id, item_ids)
         SELECT 'publication_corrected', observation_id, ARRAY[trade_item_id] FROM withdrawn
         ON CONFLICT DO NOTHING",
    ).bind(owner).execute(&mut *tx).await?;
    tx.commit().await
}

pub struct ContributionInput {
    pub key: Uuid,
    pub item: TradeItemId,
    pub reference_version: Option<Uuid>,
    pub notes: Option<String>,
    pub input_hash: [u8; 32],
    pub observation: ObservationInput,
    pub claims: LabelClaims,
}

pub async fn submit(
    pool: &PgPool,
    owner: Uuid,
    mut input: ContributionInput,
) -> Result<Uuid, ContributionError> {
    let mut tx = pool.begin().await?;
    sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM consumer_accounts WHERE id = $1 AND deleted_at IS NULL FOR NO KEY UPDATE",
    )
    .bind(owner)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ContributionError::NotFound)?;
    if let Some((observation, hash)) = sqlx::query_as::<_, (Uuid, Vec<u8>)>(
        "SELECT observation_id, input_hash FROM contributions WHERE owner_id = $1 AND submission_key = $2",
    )
    .bind(owner).bind(input.key).fetch_optional(&mut *tx).await?
    {
        return if hash == input.input_hash { Ok(observation) } else { Err(ContributionError::ReplayConflict) };
    }

    let item = input.item.as_uuid();
    sqlx::query_scalar::<_, Uuid>("SELECT id FROM trade_items WHERE id = $1 FOR NO KEY UPDATE")
        .bind(item)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ContributionError::NotFound)?;
    let categories = sqlx::query_scalar::<_, Vec<String>>(
        "SELECT categories FROM catalog_products WHERE id = $1",
    )
    .bind(item)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ContributionError::NotFound)?;
    if let Some(pack) = input.claims.net_quantity {
        let matches: bool = sqlx::query_scalar(
            "SELECT pack_count = $2 AND each_amount = $3 AND each_unit = $4 FROM trade_items WHERE id = $1",
        )
        .bind(item).bind(i64::from(pack.count.get())).bind(pack.each.amount.as_decimal())
        .bind(pack.each.unit.symbol()).fetch_one(&mut *tx).await?;
        if !matches {
            return Err(ContributionError::PackMismatch);
        }
    }
    let previous = if let Some(version) = input.reference_version {
        Some(
            sqlx::query_as::<_, (Uuid, Json<LabelSnapshot>)>(
                "SELECT r.observation_id, v.snapshot
             FROM catalog_reviewed_observations c JOIN observation_reviews r ON r.id = c.review_id
             JOIN label_versions v ON v.id = c.label_version_id
             WHERE c.trade_item_id = $1 AND c.label_version_id = $2
             ORDER BY c.active DESC, r.decided_at DESC, r.id DESC LIMIT 1",
            )
            .bind(item)
            .bind(version)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ContributionError::NotFound)?,
        )
    } else {
        None
    };
    let reference = previous.as_ref().map(|(id, _)| *id);
    if let [only] = categories.as_slice() {
        input.observation.category =
            serde_json::from_value::<ProductCategory>(Value::String(only.clone())).ok();
    }
    let source =
        sqlx::query_scalar("SELECT id FROM sources WHERE source_key = 'consumer_contribution'")
            .fetch_one(&mut *tx)
            .await?;
    let observation = append_observation(&mut tx, input.item, source, &input.observation)
        .await?
        .ok_or(ContributionError::ReplayConflict)?;

    if input.claims.net_quantity.is_some() || input.claims.ingredients.is_some() {
        label::record_label_candidate_against(
            &mut tx,
            input.item,
            observation,
            input.claims,
            previous,
        )
        .await?;
    }
    sqlx::query(
        "INSERT INTO contributions (observation_id, trade_item_id, owner_id, submission_key, input_hash,
                                    reference_observation_id, notes, consent_version)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 1)",
    ).bind(observation).bind(item).bind(owner).bind(input.key).bind(input.input_hash.as_slice())
        .bind(reference).bind(input.notes).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(observation)
}

#[derive(sqlx::FromRow)]
pub struct ContributionRow {
    pub id: Uuid,
    pub trade_item_id: Uuid,
    pub reference_version: Option<Uuid>,
    pub notes: Option<String>,
    pub title: String,
    pub submitted_at: DateTime<Utc>,
    pub status: String,
    pub images: Value,
}

pub async fn owned(
    pool: &PgPool,
    owner: Uuid,
    exact: Option<Uuid>,
    before: Option<Uuid>,
) -> Result<Vec<ContributionRow>, ContributionError> {
    Ok(sqlx::query_as(
        "SELECT c.observation_id AS id, c.trade_item_id, prior.label_version_id AS reference_version, c.notes,
                b.name || ' ' || f.name || ' · ' || v.name AS title, c.submitted_at,
                CASE r.action WHEN 'accept' THEN 'accepted' WHEN 'correct' THEN 'corrected'
                    WHEN 'reject' THEN 'closed' ELSE
                    CASE WHEN flags.observation_id IS NULL THEN 'pending' ELSE 'needs_evidence' END END AS status,
                COALESCE((SELECT jsonb_agg(jsonb_build_object('id', i.image_id, 'panel', i.panel) ORDER BY i.panel)
                    FROM contribution_images i WHERE i.observation_id = c.observation_id), '[]'::jsonb) AS images
         FROM contributions c
         JOIN trade_items t ON t.id = c.trade_item_id JOIN variants v ON v.id = t.variant_id
         JOIN families f ON f.id = v.family_id JOIN brands b ON b.id = f.brand_id
         LEFT JOIN observation_versions prior ON prior.observation_id = c.reference_observation_id
         LEFT JOIN observation_reviews r ON r.observation_id = c.observation_id
         LEFT JOIN observation_review_flags flags ON flags.observation_id = c.observation_id
         WHERE c.owner_id = $1 AND ($2 IS NULL OR c.observation_id = $2)
           AND ($3 IS NULL OR (c.submitted_at, c.observation_id) < (
               SELECT p.submitted_at, p.observation_id FROM contributions p
               WHERE p.owner_id = $1 AND p.observation_id = $3
           ))
         ORDER BY c.submitted_at DESC, c.observation_id DESC LIMIT 21",
    ).bind(owner).bind(exact).bind(before).fetch_all(pool).await?)
}

pub async fn assert_open(pool: &PgPool, owner: Uuid, id: Uuid) -> Result<(), ContributionError> {
    let open: bool = sqlx::query_scalar(
        "SELECT r.observation_id IS NULL FROM contributions c
         LEFT JOIN observation_reviews r USING (observation_id)
         WHERE c.owner_id = $1 AND c.observation_id = $2",
    )
    .bind(owner)
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(ContributionError::NotFound)?;
    if open {
        Ok(())
    } else {
        Err(ContributionError::Closed)
    }
}

pub async fn assert_owned_image(
    pool: &PgPool,
    owner: Uuid,
    id: Uuid,
    image: Uuid,
) -> Result<(), ContributionError> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT i.image_id FROM contribution_images i JOIN contributions c USING (observation_id)
         WHERE c.owner_id = $1 AND i.observation_id = $2 AND i.image_id = $3",
    )
    .bind(owner)
    .bind(id)
    .bind(image)
    .fetch_optional(pool)
    .await?
    .ok_or(ContributionError::NotFound)?;
    Ok(())
}

pub async fn attach_owned_image(
    pool: &PgPool,
    owner: Uuid,
    id: Uuid,
    panel: &str,
    checksum: &[u8; 32],
) -> Result<Uuid, ContributionError> {
    let mut tx = pool.begin().await?;
    // Review uses the same trade item lock. Recheck its decision after acquiring it.
    sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM consumer_accounts WHERE id = $1 AND deleted_at IS NULL FOR KEY SHARE",
    )
    .bind(owner)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ContributionError::NotFound)?;
    sqlx::query_scalar::<_, Uuid>(
        "SELECT t.id FROM contributions c JOIN trade_items t ON t.id = c.trade_item_id
         WHERE c.owner_id = $1 AND c.observation_id = $2 FOR NO KEY UPDATE OF t",
    )
    .bind(owner)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ContributionError::NotFound)?;
    if let Some((image, stored)) = sqlx::query_as::<_, (Uuid, Vec<u8>)>(
        "SELECT i.id, i.checksum FROM contribution_images c JOIN observation_images i ON i.id = c.image_id
         WHERE c.observation_id = $1 AND c.panel = $2",
    ).bind(id).bind(panel).fetch_optional(&mut *tx).await?
    {
        return if stored == *checksum { Ok(image) } else { Err(ContributionError::PanelOccupied) };
    }
    let decided: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT FROM observation_reviews WHERE observation_id = $1)",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if decided {
        return Err(ContributionError::Closed);
    }
    sqlx::query("SELECT id FROM observations WHERE id = $1 FOR NO KEY UPDATE")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let image = evidence::record_image(&mut *tx, id, panel, checksum, "consumer").await?;
    sqlx::query(
        "INSERT INTO contribution_images (observation_id, panel, image_id) VALUES ($1, $2, $3)",
    )
    .bind(id)
    .bind(panel)
    .bind(image)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(image)
}
