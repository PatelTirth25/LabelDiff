use serde_json::Value;
use sqlx::{PgExecutor, PgPool, types::Uuid};

use crate::ReviewError;

pub async fn attach_image(
    pool: &PgPool,
    observation: Uuid,
    panel: &str,
    checksum: &[u8; 32],
    reviewer: &str,
) -> Result<Uuid, ReviewError> {
    let mut tx = pool.begin().await?;
    sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM observations o WHERE id = $1
        AND NOT EXISTS (SELECT FROM withdrawn_contributions w WHERE w.observation_id = o.id)
        FOR NO KEY UPDATE",
    )
    .bind(observation)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ReviewError::NotFound)?;
    let id = record_image(&mut *tx, observation, panel, checksum, reviewer).await?;
    tx.commit().await?;
    Ok(id)
}

pub(crate) async fn record_image<'e>(
    executor: impl PgExecutor<'e>,
    observation: Uuid,
    panel: &str,
    checksum: &[u8; 32],
    reviewer: &str,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "WITH inserted AS (
             INSERT INTO observation_images (observation_id, panel, checksum, reviewer)
             VALUES ($1, $2, $3, $4) ON CONFLICT (observation_id, panel, checksum) DO NOTHING RETURNING id
         ) SELECT id FROM inserted UNION ALL
         SELECT id FROM observation_images WHERE observation_id = $1 AND panel = $2 AND checksum = $3",
    ).bind(observation).bind(panel).bind(checksum.as_slice()).bind(reviewer)
        .fetch_one(executor).await
}

pub async fn observation_exists(pool: &PgPool, observation: Uuid) -> Result<bool, ReviewError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT FROM observations o WHERE id = $1
            AND NOT EXISTS (SELECT FROM withdrawn_contributions w WHERE w.observation_id = o.id))",
    )
    .bind(observation)
    .fetch_one(pool)
    .await?)
}

pub async fn image_checksum(
    pool: &PgPool,
    observation: Option<Uuid>,
    image: Uuid,
) -> Result<String, ReviewError> {
    let checksum = match observation {
        Some(id) => sqlx::query_scalar(
            "SELECT encode(checksum, 'hex') FROM observation_images WHERE id = $1 AND observation_id = $2
             AND NOT EXISTS (SELECT FROM withdrawn_contributions w WHERE w.observation_id = $2)",
        ).bind(image).bind(id).fetch_optional(pool).await?,
        None => sqlx::query_scalar("SELECT encode(checksum, 'hex') FROM public_evidence_previews WHERE id = $1")
            .bind(image).fetch_optional(pool).await?,
    };
    checksum.ok_or(ReviewError::NotFound)
}

pub async fn list_images(pool: &PgPool, observation: Uuid) -> Result<Value, ReviewError> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(jsonb_agg(to_jsonb(i) ORDER BY uploaded_at DESC, id), '[]'::jsonb)
         FROM (SELECT i.id, i.panel, i.uploaded_at, latest.approved AS publication_approved,
                      public.id IS NOT NULL AS public, eligible.id IS NOT NULL AS publishable
               FROM observation_images i
               LEFT JOIN publishable_observation_images eligible ON eligible.id = i.id
               LEFT JOIN public_evidence_previews public ON public.id = i.id
               LEFT JOIN LATERAL (SELECT approved FROM image_publication_reviews r WHERE r.image_id = i.id
                   ORDER BY sequence DESC LIMIT 1) latest ON true
               WHERE i.observation_id = $1 ORDER BY i.uploaded_at DESC, i.id LIMIT 100) i",
    ).bind(observation).fetch_one(pool).await?)
}

pub async fn set_image_publication(
    pool: &PgPool,
    observation: Uuid,
    image: Uuid,
    approved: bool,
    reviewer: &str,
    reason: &str,
) -> Result<(), ReviewError> {
    let mut tx = pool.begin().await?;
    sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM observation_images WHERE id = $1 AND observation_id = $2 FOR NO KEY UPDATE",
    )
    .bind(image)
    .bind(observation)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ReviewError::NotFound)?;
    if approved
        && !sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT FROM publishable_observation_images WHERE id = $1)",
        )
        .bind(image)
        .fetch_one(&mut *tx)
        .await?
    {
        return Err(ReviewError::StateConflict);
    }
    sqlx::query(
        "INSERT INTO image_publication_reviews (image_id, approved, reviewer, reason)
         SELECT $1, $2, $3, $4 WHERE NOT EXISTS (
             SELECT FROM (SELECT approved, reviewer, reason FROM image_publication_reviews
                          WHERE image_id = $1 ORDER BY sequence DESC LIMIT 1) latest
             WHERE approved = $2 AND reviewer = $3 AND reason = $4
         )",
    )
    .bind(image)
    .bind(approved)
    .bind(reviewer)
    .bind(reason)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}
