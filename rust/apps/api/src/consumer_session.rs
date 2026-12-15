use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, post},
};
use labeldiff_storage::{PgPool, contribution};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime};
use tower_sessions::{Expiry, MemoryStore, Session, SessionManagerLayer, cookie::SameSite};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::http::{ApiError, ErrorBody, review_body};

pub const COOKIE: &str = "labeldiff_consumer";
const ACCOUNT: &str = "consumer_account";

pub fn router(pool: Option<PgPool>, secure: bool) -> Router {
    crate::contribution::routes()
        .merge(crate::saved_specs::routes())
        .merge(crate::notifications::routes())
        .merge(crate::spec_draft::routes())
        .merge(crate::digest::owner_routes())
        .route("/v1/consumer/account", delete(erase))
        .route_layer(middleware::from_fn_with_state(pool.clone(), require_owner))
        .merge(crate::digest::public_routes())
        .merge(
            Router::new()
                .route("/v1/consumer/accounts", post(register))
                .route("/v1/consumer/session", post(login).delete(logout))
                .layer(DefaultBodyLimit::max(8 * 1024)),
        )
        .with_state(pool)
        .layer(middleware::from_fn(protect_forms))
        .layer(
            SessionManagerLayer::new(MemoryStore::default())
                .with_name(COOKIE)
                .with_path("/v1")
                .with_secure(secure)
                .with_same_site(SameSite::Strict),
        )
        .layer(middleware::from_fn(crate::review_session::no_cache))
}

async fn require_owner(
    State(pool): State<Option<PgPool>>,
    session: Session,
    mut request: Request,
    next: Next,
) -> Response {
    let owner = match owner(&session).await {
        Ok(owner) => owner,
        Err(error) => return error.into_response(),
    };
    let Some(pool) = pool else {
        return unavailable().into_response();
    };
    match contribution::account_active(&pool, owner).await {
        Ok(true) => {}
        Ok(false) => return unauthorized().into_response(),
        Err(_) => return unavailable().into_response(),
    }
    request.extensions_mut().insert(owner);
    next.run(request).await
}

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
    responses((status = 201, body = CreatedAccount), (status = 403, body = ErrorBody), (status = 429, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
pub async fn register(
    State(pool): State<Option<PgPool>>,
    session: Session,
) -> Result<(StatusCode, Json<CreatedAccount>), ApiError> {
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    throttle(pool, "register", 30).await?;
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
        (status = 401, body = ErrorBody), (status = 403, body = ErrorBody), (status = 429, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
pub async fn login(
    State(pool): State<Option<PgPool>>,
    session: Session,
    body: Result<Json<Credentials>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Credentials { account_key } = review_body(body)?;
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    throttle(pool, "login", 60).await?;
    let key = account_key.trim();
    if key.len() != 64 || !key.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(unauthorized());
    }
    let hash = Sha256::digest(key.to_ascii_lowercase().as_bytes()).into();
    let id = contribution::account_for_key(pool, &hash)
        .await
        .map_err(|_| unavailable())?
        .ok_or_else(unauthorized)?;
    sign_in(&session, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/v1/consumer/account", operation_id = "erase_consumer_account",
    security(("consumer_session" = [])), responses((status = 204), (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody), (status = 503, body = ErrorBody)))]
pub async fn erase(
    State(pool): State<Option<PgPool>>,
    axum::Extension(owner): axum::Extension<Uuid>,
    session: Session,
) -> Result<StatusCode, ApiError> {
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    contribution::erase_account(pool, owner)
        .await
        .map_err(|_| unavailable())?;
    // The tombstone invalidates every session, even if releasing this cookie fails.
    if session.flush().await.is_err() {
        tracing::warn!("Could not flush the session after account deletion");
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn throttle(pool: &PgPool, action: &'static str, limit: i32) -> Result<(), ApiError> {
    if contribution::allow_auth_attempt(pool, action, limit)
        .await
        .map_err(|_| unavailable())?
    {
        return Ok(());
    }
    tracing::warn!(action, "Consumer authentication quota reached");
    Err(ApiError::new(
        StatusCode::TOO_MANY_REQUESTS,
        "consumer_auth_limit",
        "Try signing in again in a minute",
    ))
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
            "Use the same-origin account form",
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
        "Consumer accounts are temporarily unavailable",
    )
}
