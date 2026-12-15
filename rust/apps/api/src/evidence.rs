use axum::{
    Json, Router,
    body::Bytes,
    extract::{
        Path, State,
        rejection::{BytesRejection, JsonRejection, PathRejection},
    },
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::{DateTime, Utc};
use image::ImageFormat;
use labeldiff_storage::{PgPool, ReviewError, evidence};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;
use utoipa::{OpenApi, ToSchema};
use uuid::Uuid;

use crate::{
    evidence_files::{self, ImageError},
    http::{ApiError, ErrorBody, review_body},
    proposal::valid_text,
    review::{ReviewState, unavailable},
};

pub(crate) static IMAGE_WORKERS: Semaphore = Semaphore::const_new(2);
static IMAGE_UPLOADS: Semaphore = Semaphore::const_new(4);

pub(crate) async fn buffer_upload(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let Ok(_permit) = IMAGE_UPLOADS.try_acquire() else {
        return unavailable().into_response();
    };
    next.run(request).await
}

#[derive(Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Panel {
    Front,
    Gtin,
    Ingredients,
    Nutrition,
    PackDetails,
}

impl Panel {
    pub(crate) fn key(&self) -> &'static str {
        match self {
            Self::Front => "front",
            Self::Gtin => "gtin",
            Self::Ingredients => "ingredients",
            Self::Nutrition => "nutrition",
            Self::PackDetails => "pack_details",
        }
    }
}

#[derive(Deserialize, Serialize, ToSchema)]
pub struct EvidenceImage {
    id: Uuid,
    panel: Panel,
    uploaded_at: DateTime<Utc>,
    publication_approved: Option<bool>,
    public: bool,
    publishable: bool,
}

#[derive(Serialize, ToSchema)]
pub struct AttachedImage {
    pub(crate) id: Uuid,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PublicationInput {
    approved: bool,
    reason: String,
}

#[utoipa::path(put, path = "/admin/v1/label-reviews/{observation}/images/panels/{panel}",
    params(("observation" = Uuid, Path), ("panel" = Panel, Path)),
    security(("reviewer_token" = []), ("reviewer_session" = [])),
    request_body(content(("image/jpeg"), ("image/png"))),
    responses((status = 200, body = AttachedImage), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 413, body = ErrorBody), (status = 415, body = ErrorBody), (status = 503, body = ErrorBody)))]
pub async fn upload(
    State(state): State<ReviewState>,
    path: Result<Path<(Uuid, Panel)>, PathRejection>,
    headers: HeaderMap,
    bytes: Result<Bytes, BytesRejection>,
) -> Result<Json<AttachedImage>, ApiError> {
    let Path((observation, panel)) = path.map_err(|_| {
        ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_evidence_path",
            "Use a valid observation ID and label panel",
        )
    })?;
    let (format, bytes) = read_upload(headers, bytes)?;
    let pool = state.pool.as_ref().ok_or_else(unavailable)?;
    if !evidence::observation_exists(pool, observation).await? {
        return Err(ReviewError::NotFound.into());
    }
    let checksum = store_upload(format, bytes).await?;
    let id =
        evidence::attach_image(pool, observation, panel.key(), &checksum, &state.reviewer).await?;
    Ok(Json(AttachedImage { id }))
}

pub(crate) fn read_upload(
    headers: HeaderMap,
    bytes: Result<Bytes, BytesRejection>,
) -> Result<(ImageFormat, Bytes), ApiError> {
    let format = match headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
    {
        Some("image/jpeg") => ImageFormat::Jpeg,
        Some("image/png") => ImageFormat::Png,
        _ => {
            return Err(ApiError::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_image",
                "Use a JPEG or PNG image",
            ));
        }
    };
    let bytes = bytes.map_err(|error| {
        if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            image_error(ImageError::TooLarge)
        } else {
            image_error(ImageError::Invalid)
        }
    })?;
    Ok((format, bytes))
}

pub(crate) async fn store_upload(format: ImageFormat, bytes: Bytes) -> Result<[u8; 32], ApiError> {
    let permit = IMAGE_WORKERS.try_acquire().map_err(|_| unavailable())?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let sanitized = evidence_files::sanitize(&bytes, format).map_err(image_error)?;
        evidence_files::store(&evidence_files::configured_dir(), sanitized)
            .map_err(|_| unavailable())
    })
    .await
    .map_err(|_| unavailable())?
}

#[utoipa::path(get, path = "/admin/v1/label-reviews/{observation}/images/{image}",
    params(("observation" = Uuid, Path), ("image" = Uuid, Path)),
    security(("reviewer_token" = []), ("reviewer_session" = [])),
    responses((status = 200, body = Vec<u8>, content_type = "image/png"), (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody), (status = 503, body = ErrorBody)))]
pub async fn private_image(
    State(state): State<ReviewState>,
    path: Result<Path<(Uuid, Uuid)>, PathRejection>,
) -> Result<Response, ApiError> {
    let (observation, image) = crate::http::uuid_path(path)?;
    image_response(state.pool.as_ref(), Some(observation), image).await
}

#[utoipa::path(put, path = "/admin/v1/label-reviews/{observation}/images/{image}/publication",
    params(("observation" = Uuid, Path), ("image" = Uuid, Path)),
    security(("reviewer_token" = []), ("reviewer_session" = [])), request_body = PublicationInput,
    responses((status = 204), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
pub async fn publication(
    State(state): State<ReviewState>,
    path: Result<Path<(Uuid, Uuid)>, PathRejection>,
    body: Result<Json<PublicationInput>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let (observation, image) = crate::http::uuid_path(path)?;
    let input = review_body(body)?;
    if !valid_text(&input.reason, 2048) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_reason",
            "Give a rights review reason up to 2048 bytes",
        ));
    }
    evidence::set_image_publication(
        state.pool.as_ref().ok_or_else(unavailable)?,
        observation,
        image,
        input.approved,
        &state.reviewer,
        input.reason.trim(),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/v1/evidence/{image}/preview", params(("image" = Uuid, Path)),
    responses((status = 200, body = Vec<u8>, content_type = "image/jpeg"), (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
async fn preview(
    State(pool): State<Option<PgPool>>,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<Response, ApiError> {
    image_response(pool.as_ref(), None, crate::http::uuid_path(path)?).await
}

pub(crate) async fn image_response(
    pool: Option<&PgPool>,
    observation: Option<Uuid>,
    image: Uuid,
) -> Result<Response, ApiError> {
    let checksum =
        evidence::image_checksum(pool.ok_or_else(unavailable)?, observation, image).await?;
    let preview = observation.is_none();
    let path = evidence_files::path(&evidence_files::configured_dir(), &checksum, preview);
    let data = tokio::fs::read(path).await.map_err(|_| unavailable())?;
    let media = if preview { "image/jpeg" } else { "image/png" };
    Ok((
        [
            (header::CONTENT_TYPE, media),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        data,
    )
        .into_response())
}

fn image_error(error: ImageError) -> ApiError {
    match error {
        ImageError::Invalid => ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_image",
            "Upload a decodable JPEG or PNG matching its media type",
        ),
        ImageError::TooLarge => ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "image_too_large",
            "Images must fit within 5 MiB, 6000 pixels per side and 12 megapixels",
        ),
        ImageError::Storage => unavailable(),
    }
}

pub fn public_router(pool: Option<PgPool>) -> Router {
    Router::new()
        .route("/v1/evidence/{image}/preview", get(preview))
        .with_state(pool)
}

#[derive(OpenApi)]
#[openapi(paths(upload, private_image, publication, preview))]
pub struct EvidenceOpenApi;
