use serde_json::Value;
use sqlx::{PgConnection, PgPool, types::Uuid};

use crate::ReviewError;

pub struct OcrCandidate {
    pub image_id: Uuid,
    pub payload: Value,
}

pub(crate) async fn images_match(
    conn: &mut PgConnection,
    source: Uuid,
    record: &str,
    gtin: &str,
    candidates: &[OcrCandidate],
) -> Result<bool, sqlx::Error> {
    let mut images: Vec<_> = candidates
        .iter()
        .map(|candidate| candidate.image_id)
        .collect();
    images.sort_unstable();
    images.dedup();
    let matched: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM observation_images image
         JOIN observations o ON o.id = image.observation_id
         JOIN identifiers i ON i.trade_item_id = o.trade_item_id AND i.retired_at IS NULL
         WHERE image.id = ANY($1) AND o.source_id = $2 AND o.source_record_key = $3
           AND i.namespace = 'gtin' AND i.scope = '' AND i.canonical_value = $4",
    )
    .bind(&images)
    .bind(source)
    .bind(record)
    .bind(gtin)
    .fetch_one(conn)
    .await?;
    Ok(matched == images.len() as i64)
}

pub(crate) async fn record_candidates(
    conn: &mut PgConnection,
    observation: Uuid,
    candidates: &[OcrCandidate],
) -> Result<(), sqlx::Error> {
    for (index, candidate) in candidates.iter().enumerate() {
        sqlx::query(
            "INSERT INTO observation_ocr_candidates (observation_id, ordinal, image_id, candidate)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(observation)
        .bind(index as i32)
        .bind(candidate.image_id)
        .bind(&candidate.payload)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub async fn candidates(pool: &PgPool, observation: Uuid) -> Result<Vec<Value>, ReviewError> {
    Ok(sqlx::query_scalar(
        "SELECT c.candidate || jsonb_build_object('ordinal', c.ordinal, 'image_id', c.image_id)
         FROM observation_ocr_candidates c WHERE c.observation_id = $1 ORDER BY c.ordinal",
    )
    .bind(observation)
    .fetch_all(pool)
    .await?)
}

pub async fn crop_source(
    pool: &PgPool,
    observation: Uuid,
    ordinal: i32,
) -> Result<(String, Value), ReviewError> {
    sqlx::query_as(
        "SELECT encode(i.checksum, 'hex'), c.candidate -> 'crop'
         FROM observation_ocr_candidates c JOIN observation_images i ON i.id = c.image_id
         WHERE c.observation_id = $1 AND c.ordinal = $2
           AND NOT EXISTS (SELECT FROM withdrawn_contributions w WHERE w.observation_id = c.observation_id)",
    )
    .bind(observation)
    .bind(ordinal)
    .fetch_optional(pool)
    .await?
    .ok_or(ReviewError::NotFound)
}
