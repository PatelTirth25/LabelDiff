use labeldiff_domain::{Gtin, IdentityConflictId, LabelClaims, TradeItemIdentity};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, Postgres, Transaction, types::Uuid};
use thiserror::Error;

use crate::{
    IdentityResolution, ObservationInput, RecordLabelError, ResolveIdentityError,
    append_observation,
    identity::resolve_gtin_in,
    observation::observation_exists,
    ocr::{self, OcrCandidate},
    record_label_candidate,
};

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("import run not found")]
    RunNotFound,
    #[error("import run is finished")]
    RunFinished,
    #[error("import ID was already used with different data")]
    IdReused,
    #[error("import database operation failed")]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Identity(#[from] ResolveIdentityError),
    #[error(transparent)]
    Label(#[from] RecordLabelError),
}

#[derive(Default, sqlx::FromRow)]
pub struct ImportCounts {
    pub recorded: i64,
    pub duplicate: i64,
    pub rejected: i64,
    pub quarantined: i64,
}

pub async fn start_import_run(
    pool: &PgPool,
    id: Uuid,
    source_key: &str,
    source_name: &str,
) -> Result<(), ImportError> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO sources (source_key, name, publication_hold_reason)
         VALUES ($1, $2, CASE WHEN $1 = 'synthetic' OR starts_with($1, 'synthetic-')
              THEN NULL ELSE 'Source publication rights review pending' END)
         ON CONFLICT (source_key) DO NOTHING",
    )
    .bind(source_key)
    .bind(source_name)
    .execute(&mut *tx)
    .await?;
    let source: Uuid = sqlx::query_scalar("SELECT id FROM sources WHERE source_key = $1")
        .bind(source_key)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO import_runs (id, source_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(id)
        .bind(source)
        .execute(&mut *tx)
        .await?;
    let established: Uuid = sqlx::query_scalar("SELECT source_id FROM import_runs WHERE id = $1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if established != source {
        return Err(ImportError::IdReused);
    }
    tx.commit().await?;
    Ok(())
}

pub async fn finish_import_run(pool: &PgPool, id: Uuid) -> Result<ImportCounts, ImportError> {
    let mut tx = pool.begin().await?;
    lock_run(&mut tx, id).await?;
    let counts = sqlx::query_as(
        "SELECT COALESCE(sum(recorded), 0) AS recorded, COALESCE(sum(duplicate), 0) AS duplicate,
                COALESCE(sum(rejected), 0) AS rejected, COALESCE(sum(quarantined), 0) AS quarantined
         FROM import_batches WHERE run_id = $1",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("UPDATE import_runs SET finished_at = CURRENT_TIMESTAMP WHERE id = $1 AND finished_at IS NULL")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(counts)
}

async fn lock_run(conn: &mut PgConnection, id: Uuid) -> Result<(Uuid, bool), ImportError> {
    sqlx::query_as(
        "SELECT source_id, finished_at IS NOT NULL FROM import_runs WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(conn)
    .await?
    .ok_or(ImportError::RunNotFound)
}

pub enum BatchStart {
    Replay(Value),
    Write(BatchWriter),
}

pub enum RecordOutcome {
    Recorded {
        observation: Uuid,
        version: Option<Uuid>,
    },
    Duplicate,
    InvalidOcrEvidence,
    Conflict(IdentityConflictId),
}

pub struct BatchWriter {
    tx: Transaction<'static, Postgres>,
    run: Uuid,
    batch: Uuid,
    source: Uuid,
    payload_hash: [u8; 32],
}

pub async fn begin_batch(
    pool: &PgPool,
    run: Uuid,
    batch: Uuid,
    payload_hash: [u8; 32],
) -> Result<BatchStart, ImportError> {
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
        .await?;
    sqlx::query("SET LOCAL lock_timeout = '5s'")
        .execute(&mut *tx)
        .await?;
    // A batch can touch many GTINs and parent rows. Serialize batch writers to avoid lock cycles.
    sqlx::query("SELECT pg_advisory_xact_lock(184152893, 1)")
        .execute(&mut *tx)
        .await?;
    let (source, finished) = lock_run(&mut tx, run).await?;
    if let Some((hash, receipt)) = sqlx::query_as::<_, (Vec<u8>, Value)>(
        "SELECT payload_hash, receipt FROM import_batches WHERE run_id = $1 AND batch_id = $2",
    )
    .bind(run)
    .bind(batch)
    .fetch_optional(&mut *tx)
    .await?
    {
        if hash != payload_hash {
            return Err(ImportError::IdReused);
        }
        tx.commit().await?;
        return Ok(BatchStart::Replay(receipt));
    }
    if finished {
        return Err(ImportError::RunFinished);
    }
    Ok(BatchStart::Write(BatchWriter {
        tx,
        run,
        batch,
        source,
        payload_hash,
    }))
}

impl BatchWriter {
    pub async fn record(
        &mut self,
        gtin: &Gtin,
        identity: &TradeItemIdentity,
        observation: &ObservationInput,
        claims: LabelClaims,
        candidates: &[OcrCandidate],
    ) -> Result<RecordOutcome, ImportError> {
        if observation_exists(&mut self.tx, self.source, observation).await? {
            return Ok(RecordOutcome::Duplicate);
        }
        if !candidates.is_empty() {
            crate::identity::lock_gtin(&mut self.tx, gtin.canonical()).await?;
            if !ocr::images_match(
                &mut self.tx,
                self.source,
                &observation.record_key,
                gtin.canonical(),
                candidates,
            )
            .await?
            {
                return Ok(RecordOutcome::InvalidOcrEvidence);
            }
        }
        let item = match resolve_gtin_in(&mut self.tx, self.source, gtin, identity).await? {
            IdentityResolution::Created(item) | IdentityResolution::Matched(item) => item,
            IdentityResolution::Conflict(conflict) => return Ok(RecordOutcome::Conflict(conflict)),
        };
        let Some(id) = append_observation(&mut self.tx, item, self.source, observation).await?
        else {
            return Ok(RecordOutcome::Duplicate);
        };
        let version = record_label_candidate(&mut self.tx, item, id, claims).await?;
        ocr::record_candidates(&mut self.tx, id, candidates).await?;
        Ok(RecordOutcome::Recorded {
            observation: id,
            version,
        })
    }

    pub async fn commit(
        mut self,
        counts: &ImportCounts,
        receipt: &Value,
    ) -> Result<(), ImportError> {
        sqlx::query(
            "INSERT INTO import_batches (run_id, batch_id, payload_hash, recorded, duplicate, rejected,
                                         quarantined, receipt)
             VALUES ($1, $2, $3, $4::bigint::integer, $5::bigint::integer, $6::bigint::integer, $7::bigint::integer, $8)",
        )
        .bind(self.run)
        .bind(self.batch)
        .bind(self.payload_hash.as_slice())
        .bind(counts.recorded)
        .bind(counts.duplicate)
        .bind(counts.rejected)
        .bind(counts.quarantined)
        .bind(receipt)
        .execute(&mut *self.tx)
        .await?;
        self.tx.commit().await?;
        Ok(())
    }
}
