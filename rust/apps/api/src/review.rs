use axum::{
    Json, Router,
    extract::{
        DefaultBodyLimit, Path, Query, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::StatusCode,
    middleware,
    routing::{delete, get, post, put},
};
use labeldiff_storage::{
    IdentityDecision, ObservationDecision, PgPool, ReviewError, conflict_details, pending_reviews,
    recent_conflict_reviews, review_identity, review_observation,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{
    IntoParams, Modify, OpenApi, ToSchema,
    openapi::{
        self,
        security::{ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme},
    },
};
use uuid::Uuid;

use crate::{
    evidence, evidence_files,
    http::{
        ApiError, ErrorBody, LocalToken, cursor_id, page_limit, query_params, review_body,
        uuid_path,
    },
    label_review, ocr_review,
    proposal::valid_text,
    review_session,
};

const CURSOR_PREFIX: &str = "v1.review:";

#[derive(Clone)]
pub(crate) struct ReviewState {
    pub pool: Option<PgPool>,
    pub reviewer: String,
}

pub fn router(pool: Option<PgPool>, token: LocalToken, reviewer: String) -> Router {
    Router::new()
        .route("/admin/v1/review-tasks", get(list))
        .route("/admin/v1/review-tasks/{id}/decision", post(decide))
        .route("/admin/v1/identity-conflicts/{id}", get(conflict))
        .route("/admin/v1/label-reviews/{id}", get(label_review::detail))
        .route(
            "/admin/v1/label-reviews/{id}/ocr/{ordinal}/crop",
            get(ocr_review::ocr_crop),
        )
        .route(
            "/admin/v1/label-reviews/{observation}/images/{image}",
            get(evidence::private_image),
        )
        .route(
            "/admin/v1/label-reviews/{observation}/images/{image}/publication",
            put(evidence::publication),
        )
        .route("/admin/v1/session", delete(review_session::logout))
        .layer(DefaultBodyLimit::max(8 * 1024))
        .route(
            "/admin/v1/label-reviews/{observation}/images/panels/{panel}",
            put(evidence::upload)
                .layer(DefaultBodyLimit::max(evidence_files::UPLOAD_LIMIT))
                .layer(middleware::from_fn(evidence::buffer_upload)),
        )
        .route_layer(middleware::from_fn_with_state(
            token,
            review_session::authorize,
        ))
        .with_state(ReviewState { pool, reviewer })
        .merge(
            Router::new()
                .route("/admin/v1/session", post(review_session::login))
                .with_state(token),
        )
        .layer(
            tower_sessions::SessionManagerLayer::new(tower_sessions::MemoryStore::default())
                .with_name(review_session::COOKIE)
                .with_path("/admin")
                .with_secure(false)
                .with_same_site(tower_sessions::cookie::SameSite::Strict),
        )
        .layer(middleware::from_fn(review_session::no_cache))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
struct TaskQuery {
    limit: Option<u16>,
    cursor: Option<String>,
}

#[derive(Serialize, ToSchema)]
struct TaskPage {
    tasks: Vec<Task>,
    next_cursor: Option<String>,
    recent_conflicts: Vec<RecentConflict>,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct RecentConflict {
    id: Uuid,
    gtin: String,
    action: String,
    decided_at: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ConflictQuery {
    query: Option<String>,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct IdentityFacts {
    brand: String,
    family: String,
    variant: String,
    market: String,
    pack_count: i64,
    each_amount: String,
    each_unit: String,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct Candidate {
    id: Uuid,
    #[serde(flatten)]
    facts: IdentityFacts,
    compatible: Option<bool>,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct AuditEntry {
    id: Uuid,
    action: String,
    reviewer: String,
    reason: String,
    decided_at: String,
    from_item: Option<Uuid>,
    to_item: Option<Uuid>,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct ConflictDetail {
    id: Uuid,
    gtin: String,
    source: String,
    publication_hold: Option<String>,
    proposed: IdentityFacts,
    current: Option<Candidate>,
    candidates: Vec<Candidate>,
    history: Vec<AuditEntry>,
    open: bool,
    can_undo: bool,
}

#[utoipa::path(get, path = "/admin/v1/identity-conflicts/{id}", params(("id" = Uuid, Path), ConflictQuery),
    security(("reviewer_token" = []), ("reviewer_session" = [])),
    responses((status = 200, description = "Private identity conflict and audit history", body = ConflictDetail),
        (status = 400, description = "Invalid query", body = ErrorBody),
        (status = 401, description = "Reviewer required", body = ErrorBody),
        (status = 404, description = "Unknown conflict", body = ErrorBody),
        (status = 503, description = "Storage unavailable", body = ErrorBody)))]
async fn conflict(
    State(state): State<ReviewState>,
    path: Result<Path<Uuid>, PathRejection>,
    query: Result<Query<ConflictQuery>, QueryRejection>,
) -> Result<Json<ConflictDetail>, ApiError> {
    let id = uuid_path(path)?;
    let query = query_params(query)?.query.unwrap_or_default();
    if query.len() > 256 || query.contains('\0') {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_query",
            "Candidate search must fit in 256 bytes",
        ));
    }
    let detail = conflict_details(
        state.pool.as_ref().ok_or_else(unavailable)?,
        id,
        &labeldiff_domain::normalize_name(&query),
    )
    .await?;
    Ok(Json(
        serde_json::from_value(detail).map_err(|_| unavailable())?,
    ))
}

#[derive(Serialize, ToSchema)]
struct Task {
    id: Uuid,
    /// Either an observation or an identity conflict.
    kind: String,
    /// Private evidence or conflicting identity details, depending on the kind.
    details: Value,
}

#[derive(Deserialize, ToSchema)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum DecisionInput {
    Accept {
        reason: String,
    },
    Reject {
        reason: String,
    },
    FlagPartial {
        reason: String,
    },
    Correct {
        reason: String,
        replaces_observation_id: Uuid,
    },
    Dismiss {
        reason: String,
    },
    Reassign {
        reason: String,
        target_trade_item_id: Uuid,
    },
    Undo {
        reason: String,
    },
}

enum Decision {
    Observation(ObservationDecision),
    Identity(IdentityDecision),
}

impl DecisionInput {
    fn into_parts(self) -> (String, Decision) {
        match self {
            Self::Accept { reason } => (reason, Decision::Observation(ObservationDecision::Accept)),
            Self::Reject { reason } => (reason, Decision::Observation(ObservationDecision::Reject)),
            Self::FlagPartial { reason } => (
                reason,
                Decision::Observation(ObservationDecision::FlagPartial),
            ),
            Self::Correct {
                reason,
                replaces_observation_id,
            } => (
                reason,
                Decision::Observation(ObservationDecision::Correct {
                    replaces_observation_id,
                }),
            ),
            Self::Dismiss { reason } => (reason, Decision::Identity(IdentityDecision::Dismiss)),
            Self::Reassign {
                reason,
                target_trade_item_id,
            } => (
                reason,
                Decision::Identity(IdentityDecision::Reassign {
                    target_trade_item_id,
                }),
            ),
            Self::Undo { reason } => (reason, Decision::Identity(IdentityDecision::Undo)),
        }
    }
}

#[derive(Serialize, ToSchema)]
struct DecisionRecorded {
    decision_id: Uuid,
}

#[utoipa::path(get, path = "/admin/v1/review-tasks", params(TaskQuery), security(("reviewer_token" = []), ("reviewer_session" = [])),
    responses((status = 200, description = "Pending review tasks", body = TaskPage),
        (status = 400, description = "Invalid query or cursor", body = ErrorBody),
        (status = 401, description = "Reviewer credential required", body = ErrorBody),
        (status = 503, description = "Review storage unavailable", body = ErrorBody)))]
async fn list(
    State(state): State<ReviewState>,
    query: Result<Query<TaskQuery>, QueryRejection>,
) -> Result<Json<TaskPage>, ApiError> {
    let query = query_params(query)?;
    let limit = page_limit(query.limit)?;
    let after = cursor_id(query.cursor.as_deref(), CURSOR_PREFIX)?;
    let pool = state.pool.as_ref().ok_or_else(unavailable)?;
    let mut rows = pending_reviews(pool, after, limit as i64 + 1).await?;
    let next_cursor =
        (rows.len() > limit).then(|| format!("{CURSOR_PREFIX}{}", rows[limit - 1].id));
    rows.truncate(limit);
    let tasks = rows
        .into_iter()
        .map(|row| Task {
            id: row.id,
            kind: row.kind,
            details: row.details,
        })
        .collect();
    let recent_conflicts =
        serde_json::from_value(recent_conflict_reviews(pool).await?).map_err(|_| unavailable())?;
    Ok(Json(TaskPage {
        tasks,
        next_cursor,
        recent_conflicts,
    }))
}

#[utoipa::path(post, path = "/admin/v1/review-tasks/{id}/decision", params(("id" = Uuid, Path)),
    request_body = DecisionInput, security(("reviewer_token" = []), ("reviewer_session" = [])),
    responses((status = 200, description = "Decision recorded", body = DecisionRecorded),
        (status = 400, description = "Invalid decision ID, body or reason", body = ErrorBody),
        (status = 401, description = "Reviewer credential required", body = ErrorBody),
        (status = 403, description = "Reviewer action requires a same-origin form", body = ErrorBody),
        (status = 404, description = "Review task absent", body = ErrorBody),
        (status = 409, description = "Decision incompatible with state or evidence", body = ErrorBody),
        (status = 413, description = "Request exceeds 8 KiB", body = ErrorBody),
        (status = 415, description = "Expected JSON", body = ErrorBody),
        (status = 503, description = "Review storage unavailable", body = ErrorBody)))]
async fn decide(
    State(state): State<ReviewState>,
    path: Result<Path<Uuid>, PathRejection>,
    body: Result<Json<DecisionInput>, JsonRejection>,
) -> Result<Json<DecisionRecorded>, ApiError> {
    let task = uuid_path(path)?;
    let (reason, decision) = review_body(body)?.into_parts();
    if !valid_text(&reason, 2048) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_reason",
            "Give a review reason up to 2048 bytes",
        ));
    }
    let pool = state.pool.as_ref().ok_or_else(unavailable)?;
    let id = match decision {
        Decision::Observation(decision) => {
            review_observation(pool, task, &state.reviewer, reason.trim(), decision).await?
        }
        Decision::Identity(decision) => {
            review_identity(pool, task, &state.reviewer, reason.trim(), decision).await?
        }
    };
    Ok(Json(DecisionRecorded { decision_id: id }))
}

impl From<ReviewError> for ApiError {
    fn from(error: ReviewError) -> Self {
        match error {
            ReviewError::NotFound => Self::new(
                StatusCode::NOT_FOUND,
                "review_task_not_found",
                "Review task not found",
            ),
            ReviewError::StateConflict => Self::new(
                StatusCode::CONFLICT,
                "review_state_conflict",
                "Decision conflicts with the current review state",
            ),
            ReviewError::UnacceptedClaims => Self::new(
                StatusCode::CONFLICT,
                "unaccepted_claims",
                "Inherited claims require accepted evidence",
            ),
            ReviewError::SourceRightsPending => Self::new(
                StatusCode::CONFLICT,
                "source_rights_pending",
                "Source publication rights are pending review",
            ),
            ReviewError::IncompatibleTarget => Self::new(
                StatusCode::CONFLICT,
                "incompatible_target",
                "Target item must match the conflicting identity",
            ),
            ReviewError::Database(_) => unavailable(),
        }
    }
}

pub(crate) fn unavailable() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "review_unavailable",
        "Review storage is unavailable",
    )
}

#[derive(OpenApi)]
#[openapi(paths(list, decide, conflict, label_review::detail, ocr_review::ocr_crop, review_session::login, review_session::logout), modifiers(&ReviewerAuth))]
pub struct ReviewOpenApi;

struct ReviewerAuth;

impl Modify for ReviewerAuth {
    fn modify(&self, spec: &mut openapi::OpenApi) {
        spec.components
            .as_mut()
            .expect("review schemas")
            .add_security_scheme(
                "reviewer_session",
                SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::new(review_session::COOKIE))),
            );
        spec.components
            .as_mut()
            .expect("review schemas")
            .add_security_scheme(
                "reviewer_token",
                SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
            );
    }
}
