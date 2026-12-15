use axum::{
    Json, Router,
    body::Bytes,
    extract::{
        DefaultBodyLimit, Path, State,
        rejection::{BytesRejection, JsonRejection, PathRejection},
    },
    http::StatusCode,
    middleware,
    routing::post,
};
use labeldiff_storage::{
    BatchStart, ImportCounts, ImportError, PgPool, RecordOutcome, begin_batch, finish_import_run,
    start_import_run,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{
    Modify, OpenApi, ToSchema,
    openapi::{
        self,
        security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
    },
};
use uuid::Uuid;

pub use crate::http::LocalToken as ImportToken;
use crate::http::{ApiError, ErrorBody, authenticate};
use crate::proposal::{ProposalV1, hash_json, prepare_proposal, valid_text};

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;

const MAX_BODY_BYTES: usize = 256 * 1024;
const MAX_BATCH_ROWS: usize = 100;

pub fn router(pool: Option<PgPool>, token: ImportToken) -> Router {
    Router::new()
        .route("/internal/v1/import-runs", post(start))
        .route("/internal/v1/import-runs/{id}/batches", post(batch))
        .route("/internal/v1/import-runs/{id}/finish", post(finish))
        .route_layer(middleware::from_fn_with_state(token, authenticate))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(pool)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct StartRun {
    run_id: Uuid,
    #[schema(min_length = 1, max_length = 512)]
    source: String,
    #[schema(min_length = 1, max_length = 512)]
    source_name: String,
}

#[derive(Serialize, ToSchema)]
struct RunStarted {
    run_id: Uuid,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct BatchInput {
    batch_id: Uuid,
    /// Invalid proposals receive row-level errors in the receipt.
    #[schema(value_type = Vec<ProposalV1>, min_items = 1, max_items = 100)]
    proposals: Vec<Value>,
}

#[derive(Serialize, ToSchema)]
struct Counts {
    recorded: i64,
    duplicate: i64,
    rejected: i64,
    quarantined: i64,
}

impl From<&ImportCounts> for Counts {
    fn from(counts: &ImportCounts) -> Self {
        Self {
            recorded: counts.recorded,
            duplicate: counts.duplicate,
            rejected: counts.rejected,
            quarantined: counts.quarantined,
        }
    }
}

#[derive(Serialize, ToSchema)]
struct Receipt {
    run_id: Uuid,
    batch_id: Uuid,
    counts: Counts,
    rows: Vec<RowResult>,
}

#[derive(Serialize, ToSchema)]
struct RunFinished {
    run_id: Uuid,
    counts: Counts,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum RowStatus {
    Recorded,
    Duplicate,
    Rejected,
    Quarantined,
}

#[derive(Serialize, ToSchema)]
struct RowResult {
    /// Zero-based position in the submitted batch.
    index: usize,
    status: RowStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    observation_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    version_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    conflict_id: Option<Uuid>,
}

impl From<ImportError> for ApiError {
    fn from(error: ImportError) -> Self {
        match error {
            ImportError::RunNotFound => Self::new(
                StatusCode::NOT_FOUND,
                "run_not_found",
                "Import run not found",
            ),
            ImportError::RunFinished => Self::new(
                StatusCode::CONFLICT,
                "run_finished",
                "Import run is finished",
            ),
            ImportError::IdReused => Self::new(
                StatusCode::CONFLICT,
                "id_reused",
                "Import ID was already used with different data",
            ),
            _ => database_unavailable(),
        }
    }
}

fn database_unavailable() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "import_unavailable",
        "Import storage is unavailable. Retry with the same ID",
    )
}

fn json_body<T>(body: Result<Json<T>, JsonRejection>) -> Result<T, ApiError> {
    body.map(|Json(value)| value)
        .map_err(|error| body_error(error.status()))
}

fn body_error(status: StatusCode) -> ApiError {
    match status {
        StatusCode::PAYLOAD_TOO_LARGE => ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "body_too_large",
            "Import request exceeds 256 KiB",
        ),
        StatusCode::UNSUPPORTED_MEDIA_TYPE => ApiError::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media_type",
            "Use application/json",
        ),
        _ => ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Invalid import request body",
        ),
    }
}

fn run_id(path: Result<Path<Uuid>, PathRejection>) -> Result<Uuid, ApiError> {
    path.map(|Path(id)| id).map_err(|_| {
        ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_run_id",
            "Import run ID must be a UUID",
        )
    })
}

#[utoipa::path(post, path = "/internal/v1/import-runs", request_body = StartRun,
    security(("import_token" = [])),
    responses((status = 200, description = "Run registered", body = RunStarted),
        (status = 400, description = "Invalid run", body = ErrorBody),
        (status = 401, description = "Unauthorized", body = ErrorBody),
        (status = 409, description = "ID reused", body = ErrorBody),
        (status = 413, description = "Request too large", body = ErrorBody),
        (status = 415, description = "Expected JSON", body = ErrorBody),
        (status = 503, description = "Unavailable", body = ErrorBody)))]
async fn start(
    State(pool): State<Option<PgPool>>,
    body: Result<Json<StartRun>, JsonRejection>,
) -> Result<Json<RunStarted>, ApiError> {
    let body = json_body(body)?;
    if !(valid_text(&body.source, 512) && valid_text(&body.source_name, 512))
        || body.source == "consumer_contribution"
        || body.source.starts_with("price/")
    {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_source",
            "Provide a source key and display name",
        ));
    }
    let pool = pool.as_ref().ok_or_else(database_unavailable)?;
    start_import_run(pool, body.run_id, &body.source, &body.source_name).await?;
    Ok(Json(RunStarted {
        run_id: body.run_id,
    }))
}

#[utoipa::path(post, path = "/internal/v1/import-runs/{id}/batches", request_body = BatchInput,
    security(("import_token" = [])),
    params(("id" = Uuid, Path, description = "Import run ID")),
    responses((status = 200, description = "Batch receipt", body = Receipt),
        (status = 400, description = "Invalid envelope or batch size", body = ErrorBody),
        (status = 401, description = "Unauthorized", body = ErrorBody),
        (status = 404, description = "Unknown run", body = ErrorBody),
        (status = 409, description = "Finished run or reused batch ID", body = ErrorBody),
        (status = 413, description = "Request too large", body = ErrorBody),
        (status = 415, description = "Expected JSON", body = ErrorBody),
        (status = 503, description = "Unavailable", body = ErrorBody)))]
async fn batch(
    State(pool): State<Option<PgPool>>,
    path: Result<Path<Uuid>, PathRejection>,
    body: Result<Json<BatchInput>, JsonRejection>,
) -> Result<Json<Value>, ApiError> {
    let run_id = run_id(path)?;
    let BatchInput {
        batch_id,
        proposals,
    } = json_body(body)?;
    if proposals.is_empty() || proposals.len() > MAX_BATCH_ROWS {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_batch_size",
            "Send between 1 and 100 proposals",
        ));
    }
    let pool = pool.as_ref().ok_or_else(database_unavailable)?;
    let payload_hash = hash_json(serde_json::to_value(&proposals).expect("JSON proposals"));
    let mut writer = match begin_batch(pool, run_id, batch_id, payload_hash).await? {
        BatchStart::Replay(receipt) => return Ok(Json(receipt)),
        BatchStart::Write(writer) => writer,
    };

    let mut counts = ImportCounts::default();
    let mut rows = Vec::with_capacity(proposals.len());
    for (index, proposal) in proposals.into_iter().enumerate() {
        let mut row = RowResult {
            index,
            status: RowStatus::Rejected,
            code: None,
            observation_id: None,
            version_id: None,
            conflict_id: None,
        };
        match prepare_proposal(proposal) {
            Err(code) => {
                counts.rejected += 1;
                row.code = Some(code);
            }
            Ok(proposal) => match writer
                .record(
                    &proposal.gtin,
                    &proposal.identity,
                    &proposal.observation,
                    proposal.claims,
                    &proposal.ocr_candidates,
                )
                .await?
            {
                RecordOutcome::Recorded {
                    observation,
                    version,
                } => {
                    counts.recorded += 1;
                    row.status = RowStatus::Recorded;
                    row.observation_id = Some(observation);
                    row.version_id = version;
                }
                RecordOutcome::Duplicate => {
                    counts.duplicate += 1;
                    row.status = RowStatus::Duplicate;
                }
                RecordOutcome::InvalidOcrEvidence => {
                    counts.rejected += 1;
                    row.code = Some("invalid_ocr_evidence");
                }
                RecordOutcome::Conflict(id) => {
                    counts.quarantined += 1;
                    row.status = RowStatus::Quarantined;
                    row.conflict_id = Some(id.as_uuid());
                    row.code = Some("identity_conflict");
                }
            },
        }
        rows.push(row);
    }
    let receipt = serde_json::to_value(Receipt {
        run_id,
        batch_id,
        counts: Counts::from(&counts),
        rows,
    })
    .expect("receipt serialization");
    writer.commit(&counts, &receipt).await?;
    Ok(Json(receipt))
}

#[utoipa::path(post, path = "/internal/v1/import-runs/{id}/finish",
    security(("import_token" = [])),
    params(("id" = Uuid, Path, description = "Import run ID")),
    responses((status = 200, description = "Final totals", body = RunFinished),
        (status = 400, description = "Invalid run ID or unexpected body", body = ErrorBody),
        (status = 401, description = "Unauthorized", body = ErrorBody),
        (status = 404, description = "Unknown run", body = ErrorBody),
        (status = 413, description = "Request too large", body = ErrorBody),
        (status = 503, description = "Unavailable", body = ErrorBody)))]
async fn finish(
    State(pool): State<Option<PgPool>>,
    path: Result<Path<Uuid>, PathRejection>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<RunFinished>, ApiError> {
    let run_id = run_id(path)?;
    if !body.map_err(|error| body_error(error.status()))?.is_empty() {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "unexpected_body",
            "Finish requests have an empty body",
        ));
    }
    let pool = pool.as_ref().ok_or_else(database_unavailable)?;
    let counts = finish_import_run(pool, run_id).await?;
    Ok(Json(RunFinished {
        run_id,
        counts: Counts::from(&counts),
    }))
}

#[derive(OpenApi)]
#[openapi(paths(start, batch, finish), components(schemas(ProposalV1)),
    modifiers(&MachineAuth))]
pub struct ImportOpenApi;

struct MachineAuth;

impl Modify for MachineAuth {
    fn modify(&self, spec: &mut openapi::OpenApi) {
        spec.components
            .as_mut()
            .expect("import schemas")
            .add_security_scheme(
                "import_token",
                SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
            );
    }
}
