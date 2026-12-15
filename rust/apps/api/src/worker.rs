use std::{error::Error, time::Duration};

use labeldiff_storage::{
    PgPool,
    reevaluation::{self, Job},
};
use tokio::time::{sleep, timeout};

use crate::{catalog::spec_preview::evaluate_published_item, saved_specs::capture_page};

const POLL_INTERVAL: Duration = Duration::from_millis(500);
// Leave time to record a retry before the storage lease expires.
const JOB_TIMEOUT: Duration = Duration::from_secs(10);

pub async fn run(once: bool) -> Result<(), Box<dyn Error>> {
    let pool = crate::database_pool()?.ok_or("DATABASE_URL is required to run the worker")?;
    if once {
        run_next(&pool).await?;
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
            delay = match run_next(&pool).await {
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

async fn run_next(pool: &PgPool) -> Result<bool, &'static str> {
    reevaluation::enqueue_events(pool)
        .await
        .map_err(|_| "enqueue_events")?;
    let Some(job) = reevaluation::claim(pool).await.map_err(|_| "claim_job")? else {
        return Ok(false);
    };
    let reason = match timeout(JOB_TIMEOUT, handle(pool, &job)).await {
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

async fn handle(pool: &PgPool, job: &Job) -> Result<(), &'static str> {
    let Some((version, item)) = job.target() else {
        return reevaluation::fan_out(pool, job)
            .await
            .map_err(|_| "fan_out");
    };
    let spec = reevaluation::active_specification(pool, version)
        .await
        .map_err(|_| "load_specification")?;
    let evaluation = match spec {
        Some(spec) => evaluate_published_item(pool, &spec, item)
            .await
            .map_err(|_| "evaluate_item")?
            .map(|page| capture_page(page, 1))
            .transpose()
            .map_err(|_| "capture_result")?,
        None => None,
    };
    reevaluation::save_result(pool, job, version, evaluation)
        .await
        .map_err(|_| "save_result")
}
