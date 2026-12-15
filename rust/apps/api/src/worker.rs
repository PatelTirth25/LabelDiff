use std::{
    error::Error,
    time::{Duration, SystemTime},
};

use chrono::{DateTime, Utc};
use labeldiff_storage::{
    PgPool,
    reevaluation::{self, EvaluationOutcome, Job},
};
use tokio::time::{sleep, timeout};

use crate::{catalog::spec_preview::evaluate_published_item, saved_specs::capture_page};

const POLL_INTERVAL: Duration = Duration::from_millis(500);
// Leave time to record a retry before the storage lease expires.
const JOB_TIMEOUT: Duration = Duration::from_secs(10);

pub async fn run(once: bool) -> Result<(), Box<dyn Error>> {
    let pool = crate::database_pool()?.ok_or("DATABASE_URL is required to run the worker")?;
    let digest = crate::digest::mode()?;
    if once {
        tick(&pool, digest.as_ref()).await?;
    } else {
        tracing::info!("LabelDiff reevaluation worker started");
        let shutdown = crate::shutdown_signal();
        tokio::pin!(shutdown);
        let mut delay = Duration::ZERO;
        loop {
            tokio::select! {
                biased;
                () = &mut shutdown => break,
                () = sleep(delay) => {},
            }
            delay = match tick(&pool, digest.as_ref()).await {
                Ok(true) => Duration::ZERO,
                Ok(false) => POLL_INTERVAL,
                Err(reason) => {
                    tracing::warn!(reason, "Could not advance reevaluation queue");
                    POLL_INTERVAL
                }
            };
        }
    }
    pool.close().await;
    Ok(())
}

async fn tick(pool: &PgPool, mode: Option<&crate::digest::Mode>) -> Result<bool, &'static str> {
    let reevaluated = run_next(pool, || SystemTime::now().into()).await?;
    let delivered = match mode {
        Some(mode) => crate::digest::work(pool, mode).await?,
        None => false,
    };
    Ok(reevaluated || delivered)
}

async fn run_next(pool: &PgPool, now: impl Fn() -> DateTime<Utc>) -> Result<bool, &'static str> {
    reevaluation::enqueue_freshness(pool, now())
        .await
        .map_err(|_| "enqueue_freshness")?;
    reevaluation::enqueue_events(pool)
        .await
        .map_err(|_| "enqueue_events")?;
    let Some(job) = reevaluation::claim(pool).await.map_err(|_| "claim_job")? else {
        return Ok(false);
    };
    let reason = match timeout(JOB_TIMEOUT, handle(pool, &job, now())).await {
        Ok(Ok(())) => return Ok(true),
        Ok(Err(reason)) => reason,
        Err(_) => "job_timeout",
    };
    tracing::warn!(job_id = %job.id, reason, "Reevaluation job failed");
    reevaluation::retry(pool, &job, reason)
        .await
        .map_err(|_| "record_retry")?;
    Ok(true)
}

async fn handle(pool: &PgPool, job: &Job, now: DateTime<Utc>) -> Result<(), &'static str> {
    let Some((version, item)) = job.target() else {
        return reevaluation::fan_out(pool, job)
            .await
            .map_err(|_| "fan_out");
    };
    let spec = reevaluation::active_specification(pool, version)
        .await
        .map_err(|_| "load_specification")?;
    let outcome = match spec {
        Some(spec) => match evaluate_published_item(pool, &spec, item, now)
            .await
            .map_err(|_| "evaluate_item")?
        {
            Some(page) => {
                EvaluationOutcome::Captured(capture_page(page, 1).map_err(|_| "capture_result")?)
            }
            None => EvaluationOutcome::Unpublished(now),
        },
        None => EvaluationOutcome::Skipped,
    };
    reevaluation::save_result(pool, job, version, outcome)
        .await
        .map_err(|_| "save_result")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "requires a disposable PostgreSQL fixture and an explicit UTC clock"]
    async fn postgres_freshness_at() {
        let database = std::env::var("LABELDIFF_FRESHNESS_TEST_DATABASE").unwrap();
        let now = std::env::var("LABELDIFF_FRESHNESS_TEST_TIME")
            .unwrap()
            .parse()
            .unwrap();
        let pool = labeldiff_storage::connect_lazy(&database).unwrap();
        for _ in 0..128 {
            if !run_next(&pool, || now).await.unwrap() {
                pool.close().await;
                return;
            }
        }
        panic!("freshness fixture did more work than expected");
    }
}
