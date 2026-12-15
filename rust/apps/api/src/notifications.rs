use axum::{
    Extension, Json, Router,
    extract::{
        Path, Query, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::StatusCode,
    routing::{get, put},
};
use chrono::{DateTime, NaiveDate, Utc};
use labeldiff_storage::{PgPool, notifications as storage};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, OpenApi, ToSchema};
use uuid::Uuid;

use crate::http::{ApiError, ErrorBody, cursor_id, query_params, uuid_path};

const PREFIX: &str = "v1.notifications:";
const PAGE_SIZE: usize = 20;

pub fn routes() -> Router<Option<PgPool>> {
    Router::new()
        .route("/v1/notifications", get(list))
        .route("/v1/notifications/{id}/read", put(mark_read))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
struct NotificationQuery {
    cursor: Option<String>,
}

#[derive(Serialize, ToSchema)]
struct InboxEntry {
    id: Uuid,
    spec_id: Uuid,
    spec_version_id: Uuid,
    spec_name: String,
    item_id: Uuid,
    product_name: Option<String>,
    evaluation_id: Option<Uuid>,
    kind: String,
    previous_state: Option<String>,
    state: Option<String>,
    reason: Option<String>,
    price_crossing: Option<String>,
    observed_on: Option<NaiveDate>,
    created_at: DateTime<Utc>,
    read_at: Option<DateTime<Utc>>,
}

impl From<storage::Notification> for InboxEntry {
    fn from(row: storage::Notification) -> Self {
        Self {
            id: row.id,
            spec_id: row.spec_id,
            spec_version_id: row.spec_version_id,
            spec_name: row.spec_name,
            item_id: row.item_id,
            product_name: row.product_name,
            evaluation_id: row.evaluation_id,
            kind: row.kind,
            previous_state: row.previous_state,
            state: row.state,
            reason: row.reason,
            price_crossing: row.price_crossing,
            observed_on: row.observed_on,
            created_at: row.created_at,
            read_at: row.read_at,
        }
    }
}

#[derive(Serialize, ToSchema)]
struct InboxPage {
    items: Vec<InboxEntry>,
    next_cursor: Option<String>,
}

#[utoipa::path(get, path = "/v1/notifications", operation_id = "list_consumer_notifications",
    params(NotificationQuery), security(("consumer_session" = [])),
    responses((status = 200, body = InboxPage), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn list(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    query: Result<Query<NotificationQuery>, QueryRejection>,
) -> Result<Json<InboxPage>, ApiError> {
    let query = query_params(query)?;
    let after = cursor_id(query.cursor.as_deref(), PREFIX)?;
    let mut rows = storage::list(pool.as_ref().ok_or_else(unavailable)?, owner, after)
        .await
        .map_err(|_| unavailable())?;
    let next_cursor =
        (rows.len() > PAGE_SIZE).then(|| format!("{PREFIX}{}", rows[PAGE_SIZE - 1].id));
    rows.truncate(PAGE_SIZE);
    Ok(Json(InboxPage {
        items: rows.into_iter().map(InboxEntry::from).collect(),
        next_cursor,
    }))
}

#[utoipa::path(put, path = "/v1/notifications/{id}/read", operation_id = "mark_consumer_notification_read",
    params(("id" = Uuid, Path)), security(("consumer_session" = [])),
    responses((status = 204, description = "Notification marked as read"), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn mark_read(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let id = uuid_path(id)?;
    if storage::mark_read(pool.as_ref().ok_or_else(unavailable)?, owner, id)
        .await
        .map_err(|_| unavailable())?
    {
        return Ok(StatusCode::NO_CONTENT);
    }
    Err(ApiError::new(
        StatusCode::NOT_FOUND,
        "notification_not_found",
        "Notification is unavailable",
    ))
}

fn unavailable() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "notifications_unavailable",
        "Notifications are temporarily unavailable",
    )
}

#[derive(OpenApi)]
#[openapi(paths(list, mark_read))]
pub struct NotificationOpenApi;
