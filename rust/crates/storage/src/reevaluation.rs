use chrono::{DateTime, Utc};
use labeldiff_domain::purchase_spec::PurchaseSpec;
use sqlx::{
    PgConnection, PgPool, Postgres, Transaction,
    types::{Json, Uuid},
};

use crate::{
    notifications,
    saved_specs::{CapturedEvaluation, SavedError, insert_evaluation},
};

const MAX_ATTEMPTS: i16 = 5;
const LEASE_SECONDS: i32 = 30;

#[derive(sqlx::FromRow)]
pub struct Job {
    pub id: Uuid,
    event_id: i64,
    spec_version_id: Option<Uuid>,
    item_id: Option<Uuid>,
    lease_token: Uuid,
}

impl Job {
    pub fn target(&self) -> Option<(Uuid, Uuid)> {
        self.spec_version_id.zip(self.item_id)
    }
}

pub enum EvaluationOutcome {
    Skipped,
    Unpublished(DateTime<Utc>),
    Captured(CapturedEvaluation),
}

pub async fn enqueue_freshness(pool: &PgPool, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH due AS MATERIALIZED (
             SELECT f.spec_version_id, f.trade_item_id, gen_random_uuid() AS event_key
             FROM spec_freshness_schedule f
             JOIN purchase_spec_versions v ON v.id = f.spec_version_id
             JOIN purchase_specs s ON s.id = v.spec_id
             WHERE f.next_run_at <= $1 AND s.monitoring_enabled AND s.deleted_at IS NULL
               AND NOT EXISTS (
                   SELECT FROM purchase_spec_versions later WHERE later.spec_id = v.spec_id AND later.revision > v.revision
               )
             ORDER BY f.next_run_at, f.spec_version_id, f.trade_item_id
             LIMIT 32 FOR UPDATE OF f SKIP LOCKED
         ), events AS (
             INSERT INTO catalog_outbox (event_type, source_id, item_ids, dispatched_at)
             SELECT 'freshness_due', event_key, ARRAY[trade_item_id], $1 FROM due
             RETURNING id, source_id
         ), enqueued AS (
             INSERT INTO reevaluation_jobs (event_id, spec_version_id, item_id)
             SELECT events.id, due.spec_version_id, due.trade_item_id
             FROM events JOIN due ON due.event_key = events.source_id
         )
         UPDATE spec_freshness_schedule f SET next_run_at = spec_next_run($1, NULL)
         FROM due WHERE f.spec_version_id = due.spec_version_id AND f.trade_item_id = due.trade_item_id",
    )
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn enqueue_events(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH pending AS MATERIALIZED (
             SELECT id FROM catalog_outbox WHERE dispatched_at IS NULL
             ORDER BY id LIMIT 32 FOR UPDATE SKIP LOCKED
         ), enqueued AS (
             INSERT INTO reevaluation_jobs (event_id) SELECT id FROM pending
             ON CONFLICT (event_id, spec_version_id, item_id) DO NOTHING
         )
         UPDATE catalog_outbox SET dispatched_at = clock_timestamp()
         WHERE id IN (SELECT id FROM pending)",
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn claim(pool: &PgPool) -> Result<Option<Job>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        "WITH exhausted AS (
             SELECT id FROM reevaluation_jobs
             WHERE status = 'running' AND attempts >= $1 AND lease_until <= statement_timestamp()
             ORDER BY lease_until, id LIMIT 32 FOR UPDATE SKIP LOCKED
         )
         UPDATE reevaluation_jobs j SET status = 'dead', lease_token = NULL, lease_until = NULL,
             last_error = 'lease_expired' FROM exhausted WHERE j.id = exhausted.id",
    )
    .bind(MAX_ATTEMPTS)
    .execute(&mut *tx)
    .await?;
    let job = sqlx::query_as(
        "WITH ready AS (
             SELECT id FROM reevaluation_jobs
             WHERE attempts < $1 AND (
                 (status = 'queued' AND available_at <= statement_timestamp())
                 OR (status = 'running' AND lease_until <= statement_timestamp())
             )
             ORDER BY COALESCE(lease_until, available_at), id LIMIT 1 FOR UPDATE SKIP LOCKED
         )
         UPDATE reevaluation_jobs j SET status = 'running', attempts = attempts + 1,
             lease_token = gen_random_uuid(), lease_until = clock_timestamp() + make_interval(secs => $2)
         FROM ready WHERE j.id = ready.id
         RETURNING j.id, j.event_id, j.spec_version_id, j.item_id, j.lease_token",
    )
    .bind(MAX_ATTEMPTS)
    .bind(LEASE_SECONDS)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(job)
}

pub async fn retry(pool: &PgPool, job: &Job, reason: &'static str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE reevaluation_jobs
         SET status = CASE WHEN attempts >= $3 THEN 'dead' ELSE 'queued' END,
             available_at = clock_timestamp() + make_interval(secs => (1 << (attempts - 1))),
             last_error = $4, lease_token = NULL, lease_until = NULL
         WHERE id = $1 AND lease_token = $2 AND lease_until > clock_timestamp()",
    )
    .bind(job.id)
    .bind(job.lease_token)
    .bind(MAX_ATTEMPTS)
    .bind(reason)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn fan_out(pool: &PgPool, job: &Job) -> Result<(), sqlx::Error> {
    let mut tx = job_transaction(pool).await?;
    if !lock_lease(&mut tx, job).await? {
        return Ok(());
    }
    sqlx::query(
        "WITH event AS MATERIALIZED (
             SELECT * FROM catalog_outbox WHERE id = $1
         ), affected_items AS (
             SELECT unnest(e.item_ids) AS id, NULL::jsonb AS price_context FROM event e
             UNION
             SELECT previous.trade_item_id, jsonb_build_object(
                 'market', listing.market, 'currency', previous.currency,
                 'location_scope', jsonb_strip_nulls(jsonb_build_object(
                     'scope', previous.location_scope,
                     'state', CASE WHEN previous.location_scope = 'city' THEN left(previous.location_key, 2) END,
                     'city', CASE WHEN previous.location_scope = 'city' THEN substr(previous.location_key, 4) END,
                     'code', CASE WHEN previous.location_scope = 'postal_code' THEN previous.location_key END
                 ))
             )
             FROM event e JOIN price_observations observed ON e.event_type = 'price_observed'
                 AND observed.id = e.source_id
             JOIN retailer_listings listing ON listing.id = observed.listing_id
             JOIN price_observations previous ON previous.listing_id = observed.listing_id
                 AND previous.price_kind = 'sale' AND previous.trade_item_id IS NOT NULL
             WHERE (observed.price_kind = 'sale' AND previous.location_scope = observed.location_scope
                    AND previous.location_key = observed.location_key AND previous.currency = observed.currency)
                OR EXISTS (SELECT FROM ambiguous_retailer_listings d WHERE d.listing_id = observed.listing_id)
         ), applicable AS (
             SELECT v.id AS version_id, p.id AS item_id
             FROM affected_items item
             JOIN catalog_products p ON p.id = item.id
             JOIN purchase_spec_versions v ON (v.specification ->> 'category') = ANY(p.categories)
             WHERE item.price_context IS NULL
                OR (v.specification -> 'price_context' @> item.price_context
                    AND v.specification -> 'requirements' @> '[{\"field\":\"price.per_kg_paise\"}]')
             UNION ALL
             SELECT v.id, p.id
             FROM event e JOIN purchase_spec_versions v ON e.event_type = 'spec_revised' AND v.id = e.source_id
             JOIN catalog_products p ON (v.specification ->> 'category') = ANY(p.categories)
             UNION
             SELECT prior.spec_version_id, prior.trade_item_id
             FROM event e JOIN spec_freshness_schedule prior ON prior.trade_item_id = ANY(e.item_ids)
             WHERE e.event_type = 'publication_corrected'
         )
         INSERT INTO reevaluation_jobs (event_id, spec_version_id, item_id)
         SELECT $1, v.id, a.item_id FROM applicable a
         JOIN purchase_spec_versions v ON v.id = a.version_id
         JOIN purchase_specs s ON s.id = v.spec_id AND s.deleted_at IS NULL AND s.monitoring_enabled
         WHERE NOT EXISTS (
             SELECT FROM purchase_spec_versions later WHERE later.spec_id = v.spec_id AND later.revision > v.revision
         )
         ON CONFLICT (event_id, spec_version_id, item_id) DO NOTHING",
    )
    .bind(job.event_id)
    .execute(&mut *tx)
    .await?;
    if complete(&mut tx, job).await? {
        tx.commit().await?;
    }
    Ok(())
}

pub async fn active_specification(
    pool: &PgPool,
    version: Uuid,
) -> Result<Option<PurchaseSpec>, sqlx::Error> {
    let specification = sqlx::query_scalar::<_, Json<PurchaseSpec>>(
        "SELECT v.specification FROM purchase_spec_versions v JOIN purchase_specs s ON s.id = v.spec_id
         WHERE v.id = $1 AND s.deleted_at IS NULL AND s.monitoring_enabled
           AND NOT EXISTS (
               SELECT FROM purchase_spec_versions later WHERE later.spec_id = v.spec_id AND later.revision > v.revision
           )",
    )
    .bind(version)
    .fetch_optional(pool)
    .await?;
    Ok(specification.map(|value| value.0))
}

pub async fn save_result(
    pool: &PgPool,
    job: &Job,
    version: Uuid,
    outcome: EvaluationOutcome,
) -> Result<(), SavedError> {
    let mut tx = job_transaction(pool).await?;
    if !lock_lease(&mut tx, job).await? {
        return Ok(());
    }
    if !matches!(outcome, EvaluationOutcome::Skipped) {
        // Serialize with revise/delete, then read the latest revision in a new
        // READ COMMITTED statement after acquiring the lock.
        let spec = sqlx::query_scalar::<_, Uuid>(
            "SELECT s.id FROM purchase_specs s JOIN purchase_spec_versions v ON v.spec_id = s.id
             WHERE v.id = $1 AND s.deleted_at IS NULL AND s.monitoring_enabled FOR NO KEY UPDATE OF s",
        )
        .bind(version)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(spec) = spec {
            let current: Uuid = sqlx::query_scalar(
                "SELECT id FROM purchase_spec_versions WHERE spec_id = $1 ORDER BY revision DESC LIMIT 1",
            )
            .bind(spec)
            .fetch_one(&mut *tx)
            .await?;
            if current == version
                && let Some(item) = job.item_id
            {
                apply_outcome(&mut tx, job, version, item, outcome).await?;
            }
        }
    }
    if complete(&mut tx, job).await? {
        tx.commit().await?;
    }
    Ok(())
}

async fn apply_outcome(
    conn: &mut PgConnection,
    job: &Job,
    version: Uuid,
    item: Uuid,
    outcome: EvaluationOutcome,
) -> Result<(), SavedError> {
    let prior = notifications::previous(conn, version, item).await?;
    match outcome {
        EvaluationOutcome::Captured(evaluation) => {
            let change =
                if let Some(prior) = &prior
                    && prior.evaluated_at < evaluation.evaluated_at
                {
                    let corrected: bool = sqlx::query_scalar(
                    "SELECT event_type = 'publication_corrected' FROM catalog_outbox WHERE id = $1",
                ).bind(job.event_id).fetch_one(&mut *conn).await?;
                    evaluation
                        .results
                        .first()
                        .and_then(|result| prior.compare(result, corrected))
                } else {
                    None
                };
            let saved = insert_evaluation(conn, version, job.id, "incremental", evaluation).await?;
            if let (Some(prior), Some(change)) = (prior, change) {
                notifications::record(conn, version, item, prior.id, Some(saved.id), change)
                    .await?;
            }
        }
        EvaluationOutcome::Unpublished(evaluated_at) => {
            if let Some(prior) = prior
                && prior.evaluated_at < evaluated_at
            {
                notifications::record(
                    conn,
                    version,
                    item,
                    prior.id,
                    None,
                    notifications::Change::retracted(),
                )
                .await?;
            }
        }
        EvaluationOutcome::Skipped => {}
    }
    Ok(())
}

async fn job_transaction(pool: &PgPool) -> Result<Transaction<'_, Postgres>, sqlx::Error> {
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
        .await?;
    // Cancel a blocked database statement before the worker's job timeout.
    sqlx::query("SET LOCAL statement_timeout = '8s'")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

async fn lock_lease(conn: &mut PgConnection, job: &Job) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM reevaluation_jobs
         WHERE id = $1 AND lease_token = $2 AND lease_until > clock_timestamp() FOR UPDATE",
    )
    .bind(job.id)
    .bind(job.lease_token)
    .fetch_optional(conn)
    .await?
    .is_some())
}

async fn complete(conn: &mut PgConnection, job: &Job) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE reevaluation_jobs SET status = 'succeeded', lease_token = NULL, lease_until = NULL, last_error = NULL
         WHERE id = $1 AND lease_token = $2 AND lease_until > clock_timestamp()",
    )
    .bind(job.id)
    .bind(job.lease_token)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() == 1)
}
