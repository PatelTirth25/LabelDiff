use axum::{
    Json,
    extract::{
        Path, Query, Request, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::{StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    code: &'static str,
    message: &'static str,
    request_id: Uuid,
}

pub struct ApiError(StatusCode, ErrorBody);

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: &'static str) -> Self {
        Self(
            status,
            ErrorBody {
                code,
                message,
                request_id: Uuid::new_v4(),
            },
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(self.1)).into_response()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LocalToken([u8; 32]);

impl LocalToken {
    pub fn new(secret: &str) -> Result<Self, &'static str> {
        if secret.len() < 32 || !secret.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err("token must have at least 32 visible ASCII characters");
        }
        Ok(Self(Sha256::digest(secret).into()))
    }

    pub fn matches(self, headers: &header::HeaderMap) -> bool {
        let mut credentials = headers.get_all(header::AUTHORIZATION).iter();
        let supplied = credentials
            .next()
            .and_then(|value| value.as_bytes().strip_prefix(b"Bearer "));
        credentials.next().is_none()
            && supplied
                .is_some_and(|value| bool::from(self.0.ct_eq(Sha256::digest(value).as_slice())))
    }
}

pub async fn authenticate(
    State(token): State<LocalToken>,
    request: Request,
    next: Next,
) -> Response {
    if token.matches(request.headers()) {
        return next.run(request).await;
    }
    let mut response = ApiError::new(
        StatusCode::UNAUTHORIZED,
        "unauthorized",
        "A valid bearer credential is required",
    )
    .into_response();
    response.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        axum::http::HeaderValue::from_static("Bearer"),
    );
    response
}

pub fn uuid_path<T>(path: Result<Path<T>, PathRejection>) -> Result<T, ApiError> {
    path.map(|Path(value)| value).map_err(|_| {
        ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_id",
            "Path IDs must be UUIDs",
        )
    })
}

pub fn query_params<T>(query: Result<Query<T>, QueryRejection>) -> Result<T, ApiError> {
    query.map(|Query(value)| value).map_err(|_| {
        ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_query",
            "Query parameters are invalid",
        )
    })
}

pub fn page_limit(limit: Option<u16>) -> Result<usize, ApiError> {
    match limit.unwrap_or(20) {
        limit @ 1..=100 => Ok(usize::from(limit)),
        _ => Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_limit",
            "Limit must be between 1 and 100",
        )),
    }
}

pub fn invalid_cursor() -> ApiError {
    ApiError::new(
        StatusCode::BAD_REQUEST,
        "invalid_cursor",
        "Cursor is invalid for this endpoint",
    )
}

pub fn cursor_id(cursor: Option<&str>, prefix: &str) -> Result<Option<Uuid>, ApiError> {
    cursor
        .map(|cursor| {
            cursor
                .strip_prefix(prefix)
                .and_then(|raw| raw.parse().ok())
                .ok_or_else(invalid_cursor)
        })
        .transpose()
}

pub fn review_body<T>(body: Result<Json<T>, JsonRejection>) -> Result<T, ApiError> {
    body.map(|Json(value)| value)
        .map_err(|error| match error.status() {
            StatusCode::PAYLOAD_TOO_LARGE => ApiError::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "body_too_large",
                "Review request exceeds 8 KiB",
            ),
            StatusCode::UNSUPPORTED_MEDIA_TYPE => ApiError::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_media_type",
                "Use application/json",
            ),
            _ => ApiError::new(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "Review request body is invalid",
            ),
        })
}
