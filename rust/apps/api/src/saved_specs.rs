use std::collections::BTreeSet;

use axum::{
    Extension, Json, Router,
    extract::{
        DefaultBodyLimit, Path, Query, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::StatusCode,
    routing::{get, put},
};
use chrono::{DateTime, TimeDelta, Utc};
use labeldiff_domain::purchase_spec::{EvaluationReason, MatchState, PurchaseSpec};
use labeldiff_storage::{
    PgPool,
    saved_specs::{
        self, CapturedEvaluation, CapturedResult, EvaluationSummary, SavedError, SpecVersion,
        Target, WrittenVersion,
    },
    watchlist,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{IntoParams, OpenApi, ToSchema};
use uuid::Uuid;

use crate::{
    catalog::spec_preview::{PreviewEntry, PreviewPage, evaluate_preview},
    http::{ApiError, ErrorBody, cursor_id, query_params, review_body, uuid_path},
};

const SAVED_LIMIT: u16 = 12;
const RULESET_VERSION: i16 = 1;
const SPECS_CURSOR: &str = "v1.specs.saved:";
const WATCH_CURSOR: &str = "v1.watchlist:";

pub fn routes() -> Router<Option<PgPool>> {
    Router::new()
        .route("/v1/specs", get(list).post(create))
        .route("/v1/specs/{id}", get(detail).patch(revise).delete(delete))
        .route("/v1/specs/{id}/matches", get(matches).post(reevaluate))
        .route("/v1/watchlist", get(watched))
        .route("/v1/watchlist/{item}", put(watch).delete(unwatch))
        .layer(DefaultBodyLimit::max(8 * 1024))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
struct SavedQuery {
    cursor: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
struct VersionQuery {
    version: Option<Uuid>,
    before_revision: Option<i32>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
struct ResultsQuery {
    version: Option<Uuid>,
    evaluation: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct SaveSpec {
    submission_key: Uuid,
    spec: PurchaseSpec,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ReviseSpec {
    submission_key: Uuid,
    base_version_id: Uuid,
    spec: PurchaseSpec,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct EvaluateSavedSpec {
    submission_key: Uuid,
    version_id: Uuid,
}

#[derive(Serialize, ToSchema)]
struct SavedReceipt {
    id: Uuid,
    version_id: Uuid,
    revision: i32,
    evaluation_id: Uuid,
    replayed: bool,
}

impl From<WrittenVersion> for SavedReceipt {
    fn from(row: WrittenVersion) -> Self {
        Self {
            id: row.spec_id,
            version_id: row.version_id,
            revision: row.revision,
            evaluation_id: row.evaluation_id,
            replayed: row.replayed,
        }
    }
}

#[derive(Serialize, ToSchema)]
struct SavedSpecSummary {
    id: Uuid,
    version_id: Uuid,
    revision: i32,
    spec: PurchaseSpec,
    updated_at: DateTime<Utc>,
    last_evaluated_at: Option<DateTime<Utc>>,
}

#[derive(Serialize, ToSchema)]
struct SavedSpecPage {
    specs: Vec<SavedSpecSummary>,
    next_cursor: Option<String>,
}

#[derive(Serialize, ToSchema)]
struct SavedRevision {
    id: Uuid,
    revision: i32,
    created_at: DateTime<Utc>,
}

#[derive(Serialize, ToSchema)]
struct SavedSpecDetail {
    id: Uuid,
    current_version_id: Uuid,
    version_id: Uuid,
    revision: i32,
    spec: PurchaseSpec,
    updated_at: DateTime<Utc>,
    revisions: Vec<SavedRevision>,
    next_before_revision: Option<i32>,
}

#[derive(Serialize, ToSchema)]
struct SavedRun {
    id: Uuid,
    evaluated_at: DateTime<Utc>,
    ruleset_version: i16,
    page_limit: i16,
    has_more: bool,
}

impl From<EvaluationSummary> for SavedRun {
    fn from(row: EvaluationSummary) -> Self {
        Self {
            id: row.id,
            evaluated_at: row.evaluated_at,
            ruleset_version: row.ruleset_version,
            page_limit: row.page_limit,
            has_more: row.has_more,
        }
    }
}

#[derive(Serialize, ToSchema)]
struct SavedCandidate {
    item_id: Uuid,
    #[schema(value_type = Option<PreviewEntry>)]
    candidate: Option<Value>,
    price_stale: bool,
    price_valid_until: Option<DateTime<Utc>>,
}

#[derive(Serialize, ToSchema)]
struct SavedMatches {
    version_id: Uuid,
    evaluation: SavedRun,
    recent_evaluations: Vec<SavedRun>,
    results: Vec<SavedCandidate>,
}

#[derive(Serialize, Deserialize, ToSchema)]
struct WatchProduct {
    brand: String,
    family: String,
    variant: String,
    pack_count: i64,
    each_amount: String,
    each_unit: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
struct WatchResult {
    spec_id: Uuid,
    version_id: Uuid,
    evaluation_id: Uuid,
    spec_name: String,
    evaluated_at: DateTime<Utc>,
    state: String,
    price_stale: bool,
    #[schema(value_type = PreviewEntry)]
    candidate: Value,
}

#[derive(Serialize, ToSchema)]
struct WatchedProduct {
    item_id: Uuid,
    added_at: DateTime<Utc>,
    product: Option<WatchProduct>,
    saved_result: Option<WatchResult>,
}

#[derive(Serialize, ToSchema)]
struct WatchPage {
    items: Vec<WatchedProduct>,
    next_cursor: Option<String>,
}

#[utoipa::path(get, path = "/v1/specs", operation_id = "list_saved_specs", params(SavedQuery), security(("consumer_session" = [])),
    responses((status = 200, body = SavedSpecPage), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn list(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    query: Result<Query<SavedQuery>, QueryRejection>,
) -> Result<Json<SavedSpecPage>, ApiError> {
    let after = cursor_id(query_params(query)?.cursor.as_deref(), SPECS_CURSOR)?;
    let mut rows = saved_specs::summaries(require_pool(&pool)?, owner, after).await?;
    let next_cursor = next_page(&mut rows, SPECS_CURSOR, |row| row.id);
    let specs = rows
        .into_iter()
        .map(|row| SavedSpecSummary {
            id: row.id,
            version_id: row.version_id,
            revision: row.revision,
            spec: row.specification.0,
            updated_at: row.created_at,
            last_evaluated_at: row.last_evaluated_at,
        })
        .collect();
    Ok(Json(SavedSpecPage { specs, next_cursor }))
}

#[utoipa::path(post, path = "/v1/specs", request_body = SaveSpec, security(("consumer_session" = [])),
    responses((status = 201, body = SavedReceipt), (status = 200, body = SavedReceipt),
        (status = 400, body = ErrorBody), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 413, body = ErrorBody),
        (status = 415, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn create(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    body: Result<Json<SaveSpec>, JsonRejection>,
) -> Result<(StatusCode, Json<SavedReceipt>), ApiError> {
    let input = review_body(body)?;
    let row = save(
        require_pool(&pool)?,
        owner,
        Target::Create,
        input.submission_key,
        &input.spec,
    )
    .await?;
    let status = if row.replayed {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    Ok((status, Json(row.into())))
}

#[utoipa::path(patch, path = "/v1/specs/{id}", params(("id" = Uuid, Path)), request_body = ReviseSpec,
    security(("consumer_session" = [])), responses((status = 200, body = SavedReceipt),
        (status = 400, body = ErrorBody), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 413, body = ErrorBody),
        (status = 415, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn revise(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    path: Result<Path<Uuid>, PathRejection>,
    body: Result<Json<ReviseSpec>, JsonRejection>,
) -> Result<Json<SavedReceipt>, ApiError> {
    let id = uuid_path(path)?;
    let input = review_body(body)?;
    let target = Target::Revise {
        spec_id: id,
        base_version_id: input.base_version_id,
    };
    let row = save(
        require_pool(&pool)?,
        owner,
        target,
        input.submission_key,
        &input.spec,
    )
    .await?;
    Ok(Json(row.into()))
}

async fn save(
    pool: &PgPool,
    owner: Uuid,
    target: Target,
    key: Uuid,
    spec: &PurchaseSpec,
) -> Result<WrittenVersion, ApiError> {
    if let Some(row) = saved_specs::replay_version(pool, owner, target, key, spec).await? {
        return Ok(row);
    }
    if let Target::Revise {
        spec_id,
        base_version_id,
    } = target
    {
        current(pool, owner, spec_id, base_version_id).await?;
    }
    let captured = capture(pool, spec).await?;
    Ok(saved_specs::write_version(pool, owner, target, key, spec, captured).await?)
}

#[utoipa::path(get, path = "/v1/specs/{id}", params(("id" = Uuid, Path), VersionQuery),
    operation_id = "saved_spec_detail", security(("consumer_session" = [])),
    responses((status = 200, body = SavedSpecDetail), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 404, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn detail(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    path: Result<Path<Uuid>, PathRejection>,
    query: Result<Query<VersionQuery>, QueryRejection>,
) -> Result<Json<SavedSpecDetail>, ApiError> {
    let id = uuid_path(path)?;
    let query = query_params(query)?;
    let pool = require_pool(&pool)?;
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await
        .map_err(|_| unavailable())?;
    let latest = saved_specs::version(&mut *tx, owner, id, None).await?;
    let current_version_id = latest.id;
    let selected = match query.version {
        Some(version) if version != latest.id => {
            saved_specs::version(&mut *tx, owner, id, Some(version)).await?
        }
        _ => latest,
    };
    let mut revisions = saved_specs::revisions(&mut *tx, owner, id, query.before_revision).await?;
    tx.commit().await.map_err(|_| unavailable())?;
    let next_before_revision = (revisions.len() > 20).then(|| revisions[19].revision);
    revisions.truncate(20);
    Ok(Json(SavedSpecDetail {
        id,
        current_version_id,
        version_id: selected.id,
        revision: selected.revision,
        spec: selected.specification.0,
        updated_at: selected.created_at,
        revisions: revisions
            .into_iter()
            .map(|row| SavedRevision {
                id: row.id,
                revision: row.revision,
                created_at: row.created_at,
            })
            .collect(),
        next_before_revision,
    }))
}

#[utoipa::path(delete, path = "/v1/specs/{id}", params(("id" = Uuid, Path)),
    operation_id = "delete_saved_spec", security(("consumer_session" = [])),
    responses((status = 204, description = "Saved specification retired"), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn delete(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    saved_specs::delete(require_pool(&pool)?, owner, uuid_path(path)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/v1/specs/{id}/matches", params(("id" = Uuid, Path), ResultsQuery),
    operation_id = "saved_spec_matches", security(("consumer_session" = [])),
    responses((status = 200, body = SavedMatches), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 404, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn matches(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    path: Result<Path<Uuid>, PathRejection>,
    query: Result<Query<ResultsQuery>, QueryRejection>,
) -> Result<Json<SavedMatches>, ApiError> {
    let id = uuid_path(path)?;
    let query = query_params(query)?;
    let mut tx = require_pool(&pool)?
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await
        .map_err(|_| unavailable())?;
    let version = saved_specs::version(&mut *tx, owner, id, query.version)
        .await?
        .id;
    let recent = saved_specs::evaluations(&mut *tx, owner, id, version, None).await?;
    let evaluation = if let Some(id_of_run) = query.evaluation {
        if let Some(row) = recent.iter().find(|row| row.id == id_of_run) {
            row.clone()
        } else {
            saved_specs::evaluations(&mut *tx, owner, id, version, Some(id_of_run))
                .await?
                .pop()
                .ok_or(SavedError::NotFound)?
        }
    } else {
        recent.first().cloned().ok_or(SavedError::NotFound)?
    };
    let results = saved_specs::results(&mut *tx, owner, id, version, evaluation.id).await?;
    tx.commit().await.map_err(|_| unavailable())?;
    Ok(Json(SavedMatches {
        version_id: version,
        evaluation: evaluation.into(),
        recent_evaluations: recent.into_iter().map(Into::into).collect(),
        results: results
            .into_iter()
            .map(|row| SavedCandidate {
                item_id: row.trade_item_id,
                candidate: row.details,
                price_stale: row.price_stale,
                price_valid_until: row.price_valid_until,
            })
            .collect(),
    }))
}

#[utoipa::path(post, path = "/v1/specs/{id}/matches", params(("id" = Uuid, Path)), request_body = EvaluateSavedSpec,
    operation_id = "evaluate_saved_spec", security(("consumer_session" = [])),
    responses((status = 200, body = SavedRun), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 413, body = ErrorBody), (status = 415, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
async fn reevaluate(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    path: Result<Path<Uuid>, PathRejection>,
    body: Result<Json<EvaluateSavedSpec>, JsonRejection>,
) -> Result<Json<SavedRun>, ApiError> {
    let id = uuid_path(path)?;
    let input = review_body(body)?;
    let pool = require_pool(&pool)?;
    if let Some(prior) =
        saved_specs::replay_evaluation(pool, owner, id, input.version_id, input.submission_key)
            .await?
    {
        return Ok(Json(prior.into()));
    }
    let version = current(pool, owner, id, input.version_id).await?;
    let captured = capture(pool, &version.specification.0).await?;
    let row =
        saved_specs::write_evaluation(pool, owner, id, version.id, input.submission_key, captured)
            .await?;
    Ok(Json(row.into()))
}

async fn current(
    pool: &PgPool,
    owner: Uuid,
    spec: Uuid,
    expected: Uuid,
) -> Result<SpecVersion, ApiError> {
    let latest = saved_specs::version(pool, owner, spec, None).await?;
    if latest.id != expected {
        return Err(SavedError::StaleRevision.into());
    }
    Ok(latest)
}

async fn capture(pool: &PgPool, spec: &PurchaseSpec) -> Result<CapturedEvaluation, ApiError> {
    let page = evaluate_preview(pool, spec, SAVED_LIMIT, None).await?;
    capture_page(page, SAVED_LIMIT as i16)
}

pub(crate) fn capture_page(page: PreviewPage, limit: i16) -> Result<CapturedEvaluation, ApiError> {
    let max_age = page
        .price_context
        .as_ref()
        .map(|context| TimeDelta::days(i64::from(context.max_age_days)));
    let mut results = Vec::with_capacity(page.candidates.len());
    for entry in page.candidates {
        let mut label_versions = Vec::new();
        let mut observation_ids = BTreeSet::new();
        let mut price_ids = BTreeSet::new();
        let mut expirations = Vec::new();
        for version in &entry.evaluation.versions {
            label_versions.push(version.version_id);
            for rule in &version.rules {
                if let Some(evidence) = rule.evidence {
                    observation_ids.insert(evidence.observation_id);
                }
                if let Some(price) = &rule.price {
                    price_ids.insert(price.observation_id);
                    if (rule.state != MatchState::Unknown
                        || rule.reason == EvaluationReason::StaleSalePrice)
                        && let Some(age) = max_age
                        && let Some(expiration) = price.observed_at.checked_add_signed(age)
                    {
                        expirations.push(expiration);
                    }
                }
            }
        }
        let state = match entry.evaluation.state {
            MatchState::Match => "match",
            MatchState::Mismatch => "mismatch",
            MatchState::Unknown => "unknown",
        };
        results.push(CapturedResult {
            item_id: entry.product.id,
            state,
            details: serde_json::to_value(entry).map_err(|_| unavailable())?,
            label_version_ids: label_versions,
            observation_ids: observation_ids.into_iter().collect(),
            price_observation_ids: price_ids.into_iter().collect(),
            price_valid_until: expirations.into_iter().min(),
        });
    }
    Ok(CapturedEvaluation {
        evaluated_at: page.evaluated_at,
        ruleset_version: RULESET_VERSION,
        page_limit: limit,
        has_more: page.next_cursor.is_some(),
        results,
    })
}

#[utoipa::path(get, path = "/v1/watchlist", params(SavedQuery), security(("consumer_session" = [])),
    responses((status = 200, body = WatchPage), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn watched(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    query: Result<Query<SavedQuery>, QueryRejection>,
) -> Result<Json<WatchPage>, ApiError> {
    let after = cursor_id(query_params(query)?.cursor.as_deref(), WATCH_CURSOR)?;
    let mut rows = watchlist::list(require_pool(&pool)?, owner, after).await?;
    let next_cursor = next_page(&mut rows, WATCH_CURSOR, |row| row.item_id);
    let items = rows
        .into_iter()
        .map(|row| {
            Ok(WatchedProduct {
                item_id: row.item_id,
                added_at: row.added_at,
                product: row
                    .product
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(|_| unavailable())?,
                saved_result: row
                    .saved_result
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(|_| unavailable())?,
            })
        })
        .collect::<Result<_, ApiError>>()?;
    Ok(Json(WatchPage { items, next_cursor }))
}

#[utoipa::path(put, path = "/v1/watchlist/{item}", params(("item" = Uuid, Path)), security(("consumer_session" = [])),
    responses((status = 204, description = "Product watched"), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
async fn watch(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    watchlist::add(require_pool(&pool)?, owner, uuid_path(path)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/v1/watchlist/{item}", params(("item" = Uuid, Path)), security(("consumer_session" = [])),
    responses((status = 204, description = "Product removed from the owner's watchlist"), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 403, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn unwatch(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    watchlist::remove(require_pool(&pool)?, owner, uuid_path(path)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn next_page<T>(rows: &mut Vec<T>, prefix: &str, id: impl Fn(&T) -> Uuid) -> Option<String> {
    let cursor = (rows.len() > 20).then(|| format!("{prefix}{}", id(&rows[19])));
    rows.truncate(20);
    cursor
}

fn require_pool(pool: &Option<PgPool>) -> Result<&PgPool, ApiError> {
    pool.as_ref().ok_or_else(unavailable)
}

fn unavailable() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "saved_specs_unavailable",
        "Saved specifications are temporarily unavailable",
    )
}

impl From<SavedError> for ApiError {
    fn from(error: SavedError) -> Self {
        match error {
            SavedError::NotFound => Self::new(
                StatusCode::NOT_FOUND,
                "saved_resource_not_found",
                "The saved specification or product is unavailable",
            ),
            SavedError::StaleRevision => Self::new(
                StatusCode::CONFLICT,
                "stale_revision",
                "This specification has a newer revision. Reload it and try again.",
            ),
            SavedError::ReplayConflict => Self::new(
                StatusCode::CONFLICT,
                "submission_conflict",
                "This submission key was used for different input.",
            ),
            SavedError::Database(_) => unavailable(),
        }
    }
}

#[derive(OpenApi)]
#[openapi(paths(
    list, create, detail, revise, delete, matches, reevaluate, watched, watch, unwatch
))]
pub struct SavedSpecsOpenApi;
