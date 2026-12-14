use axum::{
    Json,
    extract::{Request, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use labeldiff_storage::{PgPool, contribution};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime};
use tower_sessions::{Expiry, Session};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::http::{ApiError, ErrorBody, review_body};

pub const COOKIE: &str = "labeldiff_consumer";
const ACCOUNT: &str = "consumer_account";

#[derive(Serialize, ToSchema)]
pub struct CreatedAccount {
    account_key: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    account_key: String,
}

#[utoipa::path(post, path = "/v1/consumer/accounts", operation_id = "register_consumer",
    responses((status = 201, body = CreatedAccount), (status = 403, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
pub async fn register(
    State(pool): State<Option<PgPool>>,
    session: Session,
) -> Result<(StatusCode, Json<CreatedAccount>), ApiError> {
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    let account_key = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let hash = Sha256::digest(account_key.as_bytes()).into();
    let id = contribution::create_account(pool, &hash)
        .await
        .map_err(|_| unavailable())?;
    sign_in(&session, id).await?;
    Ok((StatusCode::CREATED, Json(CreatedAccount { account_key })))
}

#[utoipa::path(post, path = "/v1/consumer/session", operation_id = "login_consumer", request_body = Credentials,
    responses((status = 204, description = "Consumer session created"), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 403, body = ErrorBody), (status = 503, body = ErrorBody)))]
pub async fn login(
    State(pool): State<Option<PgPool>>,
    session: Session,
    body: Result<Json<Credentials>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Credentials { account_key } = review_body(body)?;
    let key = account_key.trim();
    if key.len() != 64 || !key.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(unauthorized());
    }
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    let hash = Sha256::digest(key.to_ascii_lowercase().as_bytes()).into();
    let id = contribution::account_for_key(pool, &hash)
        .await
        .map_err(|_| unavailable())?
        .ok_or_else(unauthorized)?;
    sign_in(&session, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/v1/consumer/session", operation_id = "logout_consumer", security(("consumer_session" = [])),
    responses((status = 204, description = "Consumer session revoked"), (status = 403, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
pub async fn logout(session: Session) -> Result<StatusCode, ApiError> {
    session.flush().await.map_err(|_| unavailable())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn sign_in(session: &Session, id: Uuid) -> Result<(), ApiError> {
    session.cycle_id().await.map_err(|_| unavailable())?;
    session.set_expiry(Some(Expiry::AtDateTime(
        OffsetDateTime::now_utc() + Duration::hours(8),
    )));
    session
        .insert(ACCOUNT, id)
        .await
        .map_err(|_| unavailable())?;
    Ok(())
}

pub async fn owner(session: &Session) -> Result<Uuid, ApiError> {
    session
        .get(ACCOUNT)
        .await
        .map_err(|_| unavailable())?
        .ok_or_else(unauthorized)
}

pub async fn protect_forms(headers: HeaderMap, request: Request, next: Next) -> Response {
    if !request.method().is_safe()
        && headers
            .get("x-labeldiff-consumer")
            .is_none_or(|value| value != "1")
    {
        return ApiError::new(
            StatusCode::FORBIDDEN,
            "consumer_csrf",
            "Use the same-origin contribution form",
        )
        .into_response();
    }
    next.run(request).await
}

fn unauthorized() -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "consumer_unauthorized",
        "A valid consumer sign-in is required",
    )
}

pub(crate) fn unavailable() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "consumer_unavailable",
        "Consumer accounts and contributions are temporarily unavailable",
    )
}
