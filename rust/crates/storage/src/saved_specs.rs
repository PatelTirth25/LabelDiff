use chrono::{DateTime, Utc};
use labeldiff_domain::purchase_spec::PurchaseSpec;
use serde_json::Value;
use sqlx::{
    PgConnection, PgExecutor, PgPool,
    types::{Json, Uuid},
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SavedError {
    #[error("the saved resource is unavailable")]
    NotFound,
    #[error("the specification has a newer revision")]
    StaleRevision,
    #[error("the submission key was already used with different input")]
    ReplayConflict,
    #[error("saved specification database operation failed")]
    Database(#[from] sqlx::Error),
}

#[derive(sqlx::FromRow)]
pub struct SpecVersion {
    pub spec_id: Uuid,
    pub id: Uuid,
    pub revision: i32,
    pub base_version_id: Option<Uuid>,
    pub specification: Json<PurchaseSpec>,
    pub created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
pub struct Revision {
    pub id: Uuid,
    pub revision: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
pub struct SpecSummary {
    pub id: Uuid,
    pub version_id: Uuid,
    pub revision: i32,
    pub specification: Json<PurchaseSpec>,
    pub last_evaluated_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, sqlx::FromRow)]
pub struct EvaluationSummary {
    pub id: Uuid,
    pub evaluated_at: DateTime<Utc>,
    pub page_limit: i16,
    pub ruleset_version: i16,
    pub has_more: bool,
}

pub struct CapturedEvaluation {
    pub evaluated_at: DateTime<Utc>,
    pub page_limit: i16,
    pub ruleset_version: i16,
    pub has_more: bool,
    pub results: Vec<CapturedResult>,
}

pub struct CapturedResult {
    pub item_id: Uuid,
    pub state: &'static str,
    pub details: Value,
    pub label_version_ids: Vec<Uuid>,
    pub observation_ids: Vec<Uuid>,
    pub price_observation_ids: Vec<Uuid>,
    pub price_valid_until: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
pub struct SavedResult {
    pub trade_item_id: Uuid,
    pub details: Option<Value>,
    pub price_stale: bool,
    pub price_valid_until: Option<DateTime<Utc>>,
}

pub struct WrittenVersion {
    pub spec_id: Uuid,
    pub version_id: Uuid,
    pub revision: i32,
    pub evaluation_id: Uuid,
    pub replayed: bool,
}

#[derive(Clone, Copy)]
pub enum Target {
    Create,
    Revise {
        spec_id: Uuid,
        base_version_id: Uuid,
    },
}

pub async fn summaries(
    pool: &PgPool,
    owner: Uuid,
    after: Option<Uuid>,
) -> Result<Vec<SpecSummary>, SavedError> {
    Ok(sqlx::query_as(
        "SELECT s.id, v.id AS version_id, v.revision, v.specification, v.created_at,
                (SELECT max(e.evaluated_at) FROM match_evaluations e WHERE e.spec_version_id = v.id) AS last_evaluated_at
         FROM purchase_specs s
         CROSS JOIN LATERAL (
             SELECT id, revision, specification, created_at FROM purchase_spec_versions
             WHERE spec_id = s.id ORDER BY revision DESC LIMIT 1
         ) v
         WHERE s.owner_id = $1 AND s.deleted_at IS NULL AND ($2 IS NULL OR s.id > $2)
         ORDER BY s.id LIMIT 21",
    ).bind(owner).bind(after).fetch_all(pool).await?)
}

pub async fn version<'e>(
    executor: impl PgExecutor<'e>,
    owner: Uuid,
    spec: Uuid,
    exact: Option<Uuid>,
) -> Result<SpecVersion, SavedError> {
    sqlx::query_as(
        "SELECT v.spec_id, v.id, v.revision, v.base_version_id, v.specification, v.created_at
         FROM purchase_specs s JOIN purchase_spec_versions v ON v.spec_id = s.id
         WHERE s.owner_id = $1 AND s.id = $2 AND s.deleted_at IS NULL AND ($3 IS NULL OR v.id = $3)
         ORDER BY v.revision DESC LIMIT 1",
    )
    .bind(owner)
    .bind(spec)
    .bind(exact)
    .fetch_optional(executor)
    .await?
    .ok_or(SavedError::NotFound)
}

pub async fn revisions<'e>(
    executor: impl PgExecutor<'e>,
    owner: Uuid,
    spec: Uuid,
    before: Option<i32>,
) -> Result<Vec<Revision>, SavedError> {
    Ok(sqlx::query_as(
        "SELECT v.id, v.revision, v.created_at FROM purchase_specs s
         JOIN purchase_spec_versions v ON v.spec_id = s.id
         WHERE s.owner_id = $1 AND s.id = $2 AND s.deleted_at IS NULL AND ($3 IS NULL OR v.revision < $3)
         ORDER BY v.revision DESC LIMIT 21",
    ).bind(owner).bind(spec).bind(before).fetch_all(executor).await?)
}

pub async fn replay_version<'e>(
    executor: impl PgExecutor<'e>,
    owner: Uuid,
    target: Target,
    key: Uuid,
    specification: &PurchaseSpec,
) -> Result<Option<WrittenVersion>, SavedError> {
    let (spec, base) = match target {
        Target::Create => (None, None),
        Target::Revise {
            spec_id,
            base_version_id,
        } => (Some(spec_id), Some(base_version_id)),
    };
    let prior = sqlx::query_as::<_, (Uuid, Uuid, i32, Option<Uuid>, Json<PurchaseSpec>, Uuid)>(
        "SELECT s.id, v.id, v.revision, v.base_version_id, v.specification, e.id
         FROM purchase_specs s JOIN purchase_spec_versions v ON v.spec_id = s.id
         JOIN match_evaluations e ON e.spec_version_id = v.id AND e.submission_key = v.submission_key
             AND e.kind = 'manual'
         WHERE s.owner_id = $1 AND s.deleted_at IS NULL AND v.submission_key = $2
           AND (($3 IS NULL AND s.create_key = $2 AND v.revision = 1) OR s.id = $3)",
    ).bind(owner).bind(key).bind(spec).fetch_optional(executor).await?;
    prior
        .map(
            |(spec_id, version_id, revision, stored_base, stored_spec, evaluation_id)| {
                if stored_base != base || &stored_spec.0 != specification {
                    return Err(SavedError::ReplayConflict);
                }
                Ok(WrittenVersion {
                    spec_id,
                    version_id,
                    revision,
                    evaluation_id,
                    replayed: true,
                })
            },
        )
        .transpose()
}

pub async fn write_version(
    pool: &PgPool,
    owner: Uuid,
    target: Target,
    key: Uuid,
    specification: &PurchaseSpec,
    evaluation: CapturedEvaluation,
) -> Result<WrittenVersion, SavedError> {
    let mut tx = pool.begin().await?;
    let (spec_id, revision, base) = match target {
        Target::Create => {
            let inserted = sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO purchase_specs (owner_id, create_key) VALUES ($1, $2)
                 ON CONFLICT (owner_id, create_key) DO NOTHING RETURNING id",
            )
            .bind(owner)
            .bind(key)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(spec_id) = inserted else {
                return replay_version(&mut *tx, owner, target, key, specification)
                    .await?
                    .ok_or(SavedError::NotFound);
            };
            (spec_id, 1, None)
        }
        Target::Revise {
            spec_id,
            base_version_id,
        } => {
            lock_spec(&mut tx, owner, spec_id).await?;
            if let Some(prior) = replay_version(&mut *tx, owner, target, key, specification).await?
            {
                return Ok(prior);
            }
            let latest = version(&mut *tx, owner, spec_id, None).await?;
            if latest.id != base_version_id {
                return Err(SavedError::StaleRevision);
            }
            let revision = latest
                .revision
                .checked_add(1)
                .ok_or(SavedError::StaleRevision)?;
            (spec_id, revision, Some(base_version_id))
        }
    };
    let version_id = sqlx::query_scalar(
        "INSERT INTO purchase_spec_versions (spec_id, revision, base_version_id, submission_key, specification)
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    ).bind(spec_id).bind(revision).bind(base).bind(key).bind(Json(specification)).fetch_one(&mut *tx).await?;
    let evaluation = insert_evaluation(&mut tx, version_id, key, "manual", evaluation).await?;
    tx.commit().await?;
    Ok(WrittenVersion {
        spec_id,
        version_id,
        revision,
        evaluation_id: evaluation.id,
        replayed: false,
    })
}

async fn lock_spec(conn: &mut PgConnection, owner: Uuid, spec: Uuid) -> Result<(), SavedError> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM purchase_specs WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL FOR NO KEY UPDATE",
    ).bind(spec).bind(owner).fetch_optional(conn).await?.ok_or(SavedError::NotFound)?;
    Ok(())
}

pub async fn delete(pool: &PgPool, owner: Uuid, spec: Uuid) -> Result<(), SavedError> {
    sqlx::query_scalar::<_, Uuid>(
        "UPDATE purchase_specs SET deleted_at = COALESCE(deleted_at, CURRENT_TIMESTAMP), monitoring_enabled = false
         WHERE id = $1 AND owner_id = $2 RETURNING id",
    ).bind(spec).bind(owner).fetch_optional(pool).await?.ok_or(SavedError::NotFound)?;
    Ok(())
}

pub async fn replay_evaluation<'e>(
    executor: impl PgExecutor<'e>,
    owner: Uuid,
    spec: Uuid,
    version: Uuid,
    key: Uuid,
) -> Result<Option<EvaluationSummary>, SavedError> {
    Ok(sqlx::query_as(
        "SELECT e.id, e.evaluated_at, e.page_limit, e.ruleset_version, e.has_more
         FROM match_evaluations e JOIN purchase_spec_versions v ON v.id = e.spec_version_id
         JOIN purchase_specs s ON s.id = v.spec_id
         WHERE s.owner_id = $1 AND s.id = $2 AND s.deleted_at IS NULL AND v.id = $3
           AND e.submission_key = $4 AND e.kind = 'manual'",
    )
    .bind(owner)
    .bind(spec)
    .bind(version)
    .bind(key)
    .fetch_optional(executor)
    .await?)
}

pub async fn write_evaluation(
    pool: &PgPool,
    owner: Uuid,
    spec: Uuid,
    expected: Uuid,
    key: Uuid,
    evaluation: CapturedEvaluation,
) -> Result<EvaluationSummary, SavedError> {
    let mut tx = pool.begin().await?;
    lock_spec(&mut tx, owner, spec).await?;
    if let Some(prior) = replay_evaluation(&mut *tx, owner, spec, expected, key).await? {
        return Ok(prior);
    }
    if version(&mut *tx, owner, spec, None).await?.id != expected {
        return Err(SavedError::StaleRevision);
    }
    let row = insert_evaluation(&mut tx, expected, key, "manual", evaluation).await?;
    tx.commit().await?;
    Ok(row)
}

pub(crate) async fn insert_evaluation(
    conn: &mut PgConnection,
    version_id: Uuid,
    key: Uuid,
    kind: &str,
    evaluation: CapturedEvaluation,
) -> Result<EvaluationSummary, SavedError> {
    let row: EvaluationSummary = sqlx::query_as(
        "INSERT INTO match_evaluations (spec_version_id, submission_key, ruleset_version, evaluated_at, page_limit, has_more, kind)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id, evaluated_at, page_limit, ruleset_version, has_more",
    ).bind(version_id).bind(key).bind(evaluation.ruleset_version).bind(evaluation.evaluated_at)
        .bind(evaluation.page_limit).bind(evaluation.has_more).bind(kind).fetch_one(&mut *conn).await?;
    for (position, item) in (0i16..).zip(evaluation.results) {
        sqlx::query(
            "INSERT INTO match_results (evaluation_id, trade_item_id, position, state, details,
                 label_version_ids, observation_ids, price_observation_ids, price_valid_until)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
        )
        .bind(row.id)
        .bind(item.item_id)
        .bind(position)
        .bind(item.state)
        .bind(item.details)
        .bind(item.label_version_ids)
        .bind(item.observation_ids)
        .bind(item.price_observation_ids)
        .bind(item.price_valid_until)
        .execute(&mut *conn)
        .await?;
        sqlx::query(
            "INSERT INTO spec_freshness_schedule AS schedule (spec_version_id, trade_item_id, evaluated_at, next_run_at)
             VALUES ($1, $2, $3, spec_next_run($3, $4))
             ON CONFLICT (spec_version_id, trade_item_id) DO UPDATE
             SET evaluated_at = EXCLUDED.evaluated_at, next_run_at = EXCLUDED.next_run_at
             WHERE EXCLUDED.evaluated_at >= schedule.evaluated_at",
        )
        .bind(version_id)
        .bind(item.item_id)
        .bind(row.evaluated_at)
        .bind(item.price_valid_until)
        .execute(&mut *conn)
        .await?;
    }
    Ok(row)
}

pub async fn evaluations<'e>(
    executor: impl PgExecutor<'e>,
    owner: Uuid,
    spec: Uuid,
    version: Uuid,
    exact: Option<Uuid>,
) -> Result<Vec<EvaluationSummary>, SavedError> {
    Ok(sqlx::query_as(
        "SELECT e.id, e.evaluated_at, e.page_limit, e.ruleset_version, e.has_more
         FROM match_evaluations e JOIN purchase_spec_versions v ON v.id = e.spec_version_id
         JOIN purchase_specs s ON s.id = v.spec_id
         WHERE s.owner_id = $1 AND s.id = $2 AND s.deleted_at IS NULL AND v.id = $3
           AND (($4 IS NULL AND e.kind = 'manual') OR e.id = $4)
         ORDER BY e.evaluated_at DESC, e.id DESC LIMIT 8",
    )
    .bind(owner)
    .bind(spec)
    .bind(version)
    .bind(exact)
    .fetch_all(executor)
    .await?)
}

pub async fn results<'e>(
    executor: impl PgExecutor<'e>,
    owner: Uuid,
    spec: Uuid,
    version: Uuid,
    evaluation: Uuid,
) -> Result<Vec<SavedResult>, SavedError> {
    Ok(sqlx::query_as(
        "SELECT m.trade_item_id, visible.details,
            COALESCE(CURRENT_TIMESTAMP > visible.price_valid_until, false) AS price_stale,
            visible.price_valid_until
         FROM match_results m JOIN match_evaluations e ON e.id = m.evaluation_id
         JOIN purchase_spec_versions v ON v.id = e.spec_version_id
         JOIN purchase_specs s ON s.id = v.spec_id
         LEFT JOIN visible_saved_match_results visible
             ON visible.evaluation_id = m.evaluation_id AND visible.trade_item_id = m.trade_item_id
         WHERE s.owner_id = $1 AND s.id = $2 AND s.deleted_at IS NULL AND v.id = $3 AND e.id = $4
         ORDER BY m.position",
    )
    .bind(owner)
    .bind(spec)
    .bind(version)
    .bind(evaluation)
    .fetch_all(executor)
    .await?)
}
