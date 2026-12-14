use labeldiff_domain::{DomainError, LabelClaims, LabelSnapshot, TradeItemId};
use sqlx::{
    Postgres, Transaction,
    types::{Json, Uuid},
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RecordLabelError {
    #[error(transparent)]
    InvalidClaim(#[from] DomainError),
    #[error("label database operation failed")]
    Database(#[from] sqlx::Error),
}

/// The caller serializes writes to the same item. Only the same source record supplies inherited claims.
pub async fn record_label_candidate(
    tx: &mut Transaction<'_, Postgres>,
    item: TradeItemId,
    observation: Uuid,
    claims: LabelClaims,
) -> Result<Option<Uuid>, RecordLabelError> {
    let previous = sqlx::query_as::<_, (Uuid, Json<LabelSnapshot>)>(
        "SELECT earlier.id, v.snapshot
         FROM observations current_observation
         JOIN observations earlier ON earlier.trade_item_id = current_observation.trade_item_id
              AND earlier.source_id = current_observation.source_id
              AND earlier.source_record_key = current_observation.source_record_key
              AND earlier.sequence < current_observation.sequence
         JOIN observation_versions ov ON ov.observation_id = earlier.id
         JOIN label_versions v ON v.id = ov.label_version_id
         WHERE current_observation.id = $1 AND v.schema_version = $2
         ORDER BY earlier.sequence DESC LIMIT 1",
    )
    .bind(observation)
    .bind(i32::from(LabelSnapshot::SCHEMA_VERSION))
    .fetch_optional(&mut **tx)
    .await?;

    record_label_candidate_against(tx, item, observation, claims, previous).await
}

/// The caller must select a trusted base observation on the same item and serialize writes.
pub(crate) async fn record_label_candidate_against(
    tx: &mut Transaction<'_, Postgres>,
    item: TradeItemId,
    observation: Uuid,
    claims: LabelClaims,
    previous: Option<(Uuid, Json<LabelSnapshot>)>,
) -> Result<Option<Uuid>, RecordLabelError> {
    let (previous_observation, snapshot) = match previous {
        Some((id, Json(previous))) => (Some(id), previous.with_claims(claims)?),
        None => (None, LabelSnapshot::from_claims(claims)?),
    };
    if snapshot.is_empty() {
        return Ok(None);
    }

    let item = item.as_uuid();
    let schema_version = i32::from(LabelSnapshot::SCHEMA_VERSION);
    let fingerprint = snapshot.fingerprint();
    let version = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO label_versions (trade_item_id, schema_version, fingerprint, snapshot)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (trade_item_id, schema_version, fingerprint) DO NOTHING RETURNING id",
    )
    .bind(item)
    .bind(schema_version)
    .bind(fingerprint.as_slice())
    .bind(Json(snapshot))
    .fetch_optional(&mut **tx)
    .await?;
    let version = match version {
        Some(id) => id,
        None => sqlx::query_scalar(
            "SELECT id FROM label_versions WHERE trade_item_id = $1 AND schema_version = $2 AND fingerprint = $3",
        )
        .bind(item)
        .bind(schema_version)
        .bind(fingerprint.as_slice())
        .fetch_one(&mut **tx)
        .await?,
    };

    sqlx::query(
        "INSERT INTO observation_versions (observation_id, label_version_id, trade_item_id)
         VALUES ($1, $2, $3)",
    )
    .bind(observation)
    .bind(version)
    .bind(item)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "WITH current_claims AS (
             SELECT id, field FROM field_claims WHERE observation_id = $1
               AND (field IN ('net_quantity', 'ingredients') OR starts_with(field, 'nutrient:'))
         )
         INSERT INTO version_claim_links (observation_id, claim_id, trade_item_id)
         SELECT $1, id, $2 FROM current_claims
         UNION ALL
         SELECT $1, prior.claim_id, $2 FROM version_claim_links prior
         JOIN field_claims f ON f.id = prior.claim_id
         WHERE prior.observation_id = $3 AND NOT EXISTS (
             SELECT FROM current_claims current_claim WHERE current_claim.field = f.field
         )",
    )
    .bind(observation)
    .bind(item)
    .bind(previous_observation)
    .execute(&mut **tx)
    .await?;
    Ok(Some(version))
}
