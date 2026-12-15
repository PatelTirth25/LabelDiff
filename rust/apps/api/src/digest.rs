use std::env;

use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, State, rejection::JsonRejection},
    http::StatusCode,
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use labeldiff_storage::{
    PgPool,
    digest::{self, Outcome},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::{OpenApi, ToSchema};
use uuid::Uuid;

use crate::{
    http::{ApiError, ErrorBody, review_body},
    integrations,
};

const SUBJECT: &str = "Your LabelDiff digest";

pub enum Mode {
    Log,
    Resend {
        key: String,
        from: String,
        origin: String,
    },
}

pub fn mode() -> Result<Option<Mode>, &'static str> {
    match env::var("NOTIFICATION_MODE").as_deref() {
        Ok("log") => Ok(Some(Mode::Log)),
        Ok("resend") => {
            let key = integrations::secret("RESEND_API_KEY")
                .ok_or("Set RESEND_API_KEY for email delivery")?;
            let from = env::var("EMAIL_DIGEST_FROM")
                .ok()
                .filter(|v| valid_email(v))
                .ok_or("Set EMAIL_DIGEST_FROM to a verified sender address")?;
            let origin = env::var("WEB_ORIGIN")
                .ok()
                .map(|v| v.trim_end_matches('/').to_owned())
                .filter(|v| valid_origin(v))
                .ok_or("Set WEB_ORIGIN to the HTTPS web origin for email links")?;
            Ok(Some(Mode::Resend { key, from, origin }))
        }
        Err(env::VarError::NotPresent) | Ok("" | "off") => Ok(None),
        _ => Err("NOTIFICATION_MODE must be off, log or resend"),
    }
}

fn valid_origin(origin: &str) -> bool {
    let Some(host) = origin.strip_prefix("https://") else {
        return false;
    };
    !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-.:".contains(&b))
}

fn valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    (1..=254).contains(&email.len())
        && (1..=64).contains(&local.len())
        && local
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".!#$%&'*+-/=?^_`{|}~".contains(&b))
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && domain.contains('.')
        && domain.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

pub async fn work(pool: &PgPool, mode: &Mode) -> Result<bool, &'static str> {
    digest::enqueue(pool).await.map_err(|_| "enqueue_digest")?;
    let Some(job) = digest::claim(pool).await.map_err(|_| "claim_digest")? else {
        return Ok(false);
    };
    if !digest::still_enabled(pool, &job)
        .await
        .map_err(|_| "check_digest_opt_in")?
    {
        digest::finish(pool, &job, Outcome::Canceled)
            .await
            .map_err(|_| "cancel_digest")?;
        return Ok(true);
    }
    let outcome = match mode {
        Mode::Log => {
            tracing::info!(delivery_id = %job.id, "Digest delivered to local log sink");
            Outcome::Sent
        }
        Mode::Resend { key, from, origin } => {
            let url = integrations::endpoint("https://api.resend.com/emails", "/emails")
                .ok_or("digest_provider_configuration")?;
            let text = format!(
                "You have new updates in LabelDiff.\n\nOpen your inbox: {origin}/notifications\n\nUnsubscribe: {origin}/notifications/unsubscribe?token={}",
                job.token
            );
            match integrations::post(
                &url,
                key,
                Some(job.id),
                &json!({
                    "from": from, "to": [job.email], "subject": SUBJECT, "text": text
                }),
            )
            .await
            {
                Ok((200..=299, body)) if body["id"].as_str().is_some() => Outcome::Sent,
                Ok((429 | 500..=599, _)) => Outcome::Retry,
                Ok((400..=499, _)) => Outcome::Failed,
                _ => Outcome::Uncertain,
            }
        }
    };
    digest::finish(pool, &job, outcome)
        .await
        .map_err(|_| "finish_digest")?;
    Ok(true)
}

pub fn owner_routes() -> Router<Option<PgPool>> {
    Router::new()
        .route("/v1/notifications/digest", get(settings).put(update))
        .layer(DefaultBodyLimit::max(1024))
}

pub fn public_routes() -> Router<Option<PgPool>> {
    Router::new()
        .route("/v1/notifications/digest/unsubscribe", post(unsubscribe))
        .layer(DefaultBodyLimit::max(1024))
}

#[derive(Serialize, ToSchema)]
struct DigestSettings {
    enabled: bool,
    email: String,
    next_run_at: Option<DateTime<Utc>>,
    delivery_configured: bool,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct DigestUpdate {
    enabled: bool,
    email: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct Unsubscribe {
    token: Uuid,
}

#[utoipa::path(get, path = "/v1/notifications/digest", operation_id = "consumer_digest_settings",
    security(("consumer_session" = [])), responses((status = 200, body = DigestSettings),
        (status = 401, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn settings(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
) -> Result<Json<DigestSettings>, ApiError> {
    let setting = digest::settings(pool.as_ref().ok_or_else(unavailable)?, owner)
        .await
        .map_err(|_| unavailable())?;
    let enabled = setting.as_ref().is_some_and(|entry| entry.enabled);
    Ok(Json(DigestSettings {
        enabled,
        email: setting
            .as_ref()
            .map(|entry| entry.email.as_str())
            .unwrap_or("")
            .to_owned(),
        next_run_at: setting
            .filter(|entry| entry.enabled)
            .map(|entry| entry.next_run_at),
        delivery_configured: mode().is_ok_and(|value| value.is_some()),
    }))
}

#[utoipa::path(put, path = "/v1/notifications/digest", operation_id = "update_consumer_digest",
    request_body = DigestUpdate, security(("consumer_session" = [])), responses((status = 204),
        (status = 400, body = ErrorBody), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
async fn update(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    body: Result<Json<DigestUpdate>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let update = review_body(body)?;
    let email = if update.enabled {
        let address = update
            .email
            .as_deref()
            .map(str::trim)
            .filter(|value| valid_email(value))
            .ok_or_else(|| {
                ApiError::new(
                    StatusCode::BAD_REQUEST,
                    "invalid_digest_email",
                    "Enter a valid digest email address",
                )
            })?;
        if !mode().is_ok_and(|value| value.is_some()) {
            return Err(unavailable());
        }
        Some(address)
    } else {
        None
    };
    digest::set(pool.as_ref().ok_or_else(unavailable)?, owner, email)
        .await
        .map_err(|_| unavailable())?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/v1/notifications/digest/unsubscribe", operation_id = "unsubscribe_consumer_digest",
    request_body = Unsubscribe, responses((status = 204), (status = 400, body = ErrorBody),
        (status = 403, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn unsubscribe(
    State(pool): State<Option<PgPool>>,
    body: Result<Json<Unsubscribe>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let input = review_body(body)?;
    digest::unsubscribe(pool.as_ref().ok_or_else(unavailable)?, input.token)
        .await
        .map_err(|_| unavailable())?;
    Ok(StatusCode::NO_CONTENT)
}

fn unavailable() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "digest_unavailable",
        "Email digest is temporarily unavailable",
    )
}

#[derive(OpenApi)]
#[openapi(paths(settings, update, unsubscribe))]
pub struct DigestOpenApi;
