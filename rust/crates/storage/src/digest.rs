use chrono::{DateTime, Utc};
use sqlx::{PgPool, types::Uuid};

#[derive(sqlx::FromRow)]
pub struct Settings {
    pub email: String,
    pub enabled: bool,
    pub next_run_at: DateTime<Utc>,
}

pub async fn settings(pool: &PgPool, owner: Uuid) -> Result<Option<Settings>, sqlx::Error> {
    sqlx::query_as("SELECT email, enabled, next_run_at FROM digest_settings WHERE owner_id = $1")
        .bind(owner)
        .fetch_optional(pool)
        .await
}

pub async fn set(pool: &PgPool, owner: Uuid, email: Option<&str>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO digest_settings AS s (owner_id, email, enabled, period_start, next_run_at)
         VALUES ($1, COALESCE($2, ''), $2 IS NOT NULL, statement_timestamp(), statement_timestamp() + interval '24 hours')
         ON CONFLICT (owner_id) DO UPDATE SET email = EXCLUDED.email, enabled = EXCLUDED.enabled,
             period_start = EXCLUDED.period_start, next_run_at = EXCLUDED.next_run_at, token = EXCLUDED.token
         WHERE s.email <> EXCLUDED.email OR s.enabled <> EXCLUDED.enabled",
    )
    .bind(owner).bind(email).execute(pool).await?;
    Ok(())
}

pub async fn unsubscribe(pool: &PgPool, token: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE digest_settings SET enabled = false, email = '' WHERE token = $1 AND enabled",
    )
    .bind(token)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn enqueue(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH due AS MATERIALIZED (
            SELECT owner_id, token, period_start FROM digest_settings
            WHERE enabled AND next_run_at <= statement_timestamp()
            ORDER BY next_run_at, owner_id LIMIT 16 FOR UPDATE SKIP LOCKED
         ), deliveries AS (
            INSERT INTO digest_deliveries (owner_id, token, period_end)
            SELECT due.owner_id, due.token, statement_timestamp() FROM due
            WHERE EXISTS (
                SELECT FROM purchase_specs s
                JOIN purchase_spec_versions v ON v.spec_id = s.id
                JOIN spec_notifications n ON n.spec_version_id = v.id
                WHERE s.owner_id = due.owner_id AND s.deleted_at IS NULL
                  AND n.created_at >= due.period_start AND n.created_at < statement_timestamp()
            )
            ON CONFLICT DO NOTHING
         )
         UPDATE digest_settings s SET period_start = statement_timestamp(),
             next_run_at = statement_timestamp() + interval '24 hours'
         FROM due WHERE s.owner_id = due.owner_id",
    )
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub struct Delivery {
    pub id: Uuid,
    pub token: Uuid,
    pub email: String,
    attempts: i16,
}

pub async fn claim(pool: &PgPool) -> Result<Option<Delivery>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        "WITH abandoned AS (
             SELECT d.id, CASE WHEN d.status = 'sending' OR d.first_attempt_at < statement_timestamp() - interval '23 hours'
                               THEN 'uncertain' ELSE 'canceled' END AS new_status
             FROM digest_deliveries d LEFT JOIN digest_settings s ON s.owner_id = d.owner_id
             WHERE (d.status = 'sending' AND d.lease_until <= statement_timestamp()) OR
                   (d.status = 'queued' AND (s.enabled IS DISTINCT FROM true OR s.token <> d.token
                    OR d.first_attempt_at < statement_timestamp() - interval '23 hours'))
             LIMIT 16 FOR UPDATE OF d SKIP LOCKED
         )
         UPDATE digest_deliveries d SET status = abandoned.new_status, lease_until = NULL
         FROM abandoned WHERE d.id = abandoned.id",
    ).execute(&mut *tx).await?;
    let job = sqlx::query_as(
        "WITH ready AS (
             SELECT d.id, s.email FROM digest_deliveries d
             JOIN digest_settings s ON s.owner_id = d.owner_id AND s.token = d.token AND s.enabled
             WHERE d.status = 'queued' AND d.available_at <= statement_timestamp()
               AND (d.first_attempt_at IS NULL OR d.first_attempt_at >= statement_timestamp() - interval '23 hours')
             ORDER BY d.available_at, d.id LIMIT 1 FOR UPDATE OF d SKIP LOCKED
         )
         UPDATE digest_deliveries d SET status = 'sending', attempts = attempts + 1,
             lease_until = statement_timestamp() + interval '30 seconds',
             first_attempt_at = COALESCE(d.first_attempt_at, statement_timestamp())
         FROM ready WHERE d.id = ready.id RETURNING d.id, d.token, ready.email, d.attempts",
    ).fetch_optional(&mut *tx).await?;
    tx.commit().await?;
    Ok(job)
}

pub enum Outcome {
    Sent,
    Retry,
    Failed,
    Uncertain,
    Canceled,
}

pub async fn still_enabled(pool: &PgPool, job: &Delivery) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM digest_settings WHERE token = $1 AND enabled AND email = $2)",
    )
    .bind(job.token)
    .bind(&job.email)
    .fetch_one(pool)
    .await
}

pub async fn finish(
    pool: &PgPool,
    delivery: &Delivery,
    outcome: Outcome,
) -> Result<(), sqlx::Error> {
    let status = match outcome {
        Outcome::Sent => "sent",
        Outcome::Retry if delivery.attempts < 4 => "queued",
        Outcome::Retry | Outcome::Failed => "failed",
        Outcome::Uncertain => "uncertain",
        Outcome::Canceled => "canceled",
    };
    sqlx::query(
        "UPDATE digest_deliveries SET status = $3, lease_until = NULL,
             available_at = statement_timestamp() + make_interval(secs => 60 * (1 << (attempts - 1)))
         WHERE id = $1 AND attempts = $2 AND status = 'sending' AND lease_until > statement_timestamp()",
    ).bind(delivery.id).bind(delivery.attempts).bind(status).execute(pool).await?;
    Ok(())
}
