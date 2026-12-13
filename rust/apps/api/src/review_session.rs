use axum::{
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use time::{Duration, OffsetDateTime};
use tower_sessions::{Expiry, Session};

use crate::http::{ApiError, ErrorBody, LocalToken};

pub const COOKIE: &str = "labeldiff_reviewer";
const SESSION_ROLE: &str = "reviewer";

#[utoipa::path(post, path = "/admin/v1/session", security(("reviewer_token" = [])),
    responses((status = 204, description = "Reviewer session created"), (status = 401, body = ErrorBody), (status = 503, body = ErrorBody)))]
pub async fn login(
    State(token): State<LocalToken>,
    session: Session,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    if !token.matches(&headers) {
        return Err(unauthorized());
    }
    session.cycle_id().await.map_err(|_| unavailable())?;
    session.set_expiry(Some(Expiry::AtDateTime(
        OffsetDateTime::now_utc() + Duration::hours(8),
    )));
    session
        .insert(SESSION_ROLE, true)
        .await
        .map_err(|_| unavailable())?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/admin/v1/session", security(("reviewer_session" = []), ("reviewer_token" = [])),
    responses((status = 204, description = "Reviewer session revoked"), (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody), (status = 503, body = ErrorBody)))]
pub async fn logout(session: Session) -> Result<StatusCode, ApiError> {
    session.flush().await.map_err(|_| unavailable())?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn authorize(
    State(token): State<LocalToken>,
    session: Session,
    request: Request,
    next: Next,
) -> Response {
    if !token.matches(request.headers()) {
        match session.get::<bool>(SESSION_ROLE).await {
            Ok(Some(true)) => {}
            Ok(_) => return unauthorized().into_response(),
            Err(_) => return unavailable().into_response(),
        }
        if !request.method().is_safe()
            && request
                .headers()
                .get("x-labeldiff-review")
                .is_none_or(|v| v != "1")
        {
            return ApiError::new(
                StatusCode::FORBIDDEN,
                "review_csrf",
                "Reviewer action requires a same-origin form",
            )
            .into_response();
        }
    }
    next.run(request).await
}

pub async fn no_cache(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("private, no-store"),
    );
    response
}

fn unauthorized() -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "unauthorized",
        "Reviewer sign-in is required",
    )
}

fn unavailable() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "session_unavailable",
        "Reviewer session is unavailable",
    )
}
