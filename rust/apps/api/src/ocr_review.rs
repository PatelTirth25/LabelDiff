use axum::{
    extract::{Path, State, rejection::PathRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use image::ImageFormat;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    evidence_files,
    http::{ApiError, ErrorBody, uuid_path},
    proposal::valid_text,
    review::{ReviewState, unavailable},
};

#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Crop {
    #[schema(maximum = 5999)]
    x: u32,
    #[schema(maximum = 5999)]
    y: u32,
    #[schema(minimum = 1, maximum = 6000)]
    width: u32,
    #[schema(minimum = 1, maximum = 6000)]
    height: u32,
}

impl Crop {
    fn fits(&self, width: u32, height: u32) -> bool {
        self.width > 0
            && self.height > 0
            && self
                .x
                .checked_add(self.width)
                .is_some_and(|end| end <= width)
            && self
                .y
                .checked_add(self.height)
                .is_some_and(|end| end <= height)
    }
}

#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OcrInput {
    pub image_id: Uuid,
    #[schema(max_length = 128)]
    field: String,
    #[schema(min_length = 1, max_length = 80)]
    engine: String,
    #[schema(max_length = 2048)]
    raw_text: String,
    #[schema(maximum = 100)]
    confidence: Option<u8>,
    ambiguous: bool,
    crop: Crop,
    #[schema(max_length = 512)]
    edit_note: Option<String>,
}

impl OcrInput {
    pub fn valid(&self) -> bool {
        valid_text(&self.field, 128)
            && valid_text(&self.engine, 80)
            && self.raw_text.len() <= 2048
            && !self.raw_text.contains('\0')
            && self.confidence.is_none_or(|value| value <= 100)
            && self.crop.fits(6000, 6000)
            && self
                .edit_note
                .as_ref()
                .is_none_or(|note| valid_text(note, 512))
    }
}

#[derive(Deserialize, Serialize, ToSchema)]
pub struct OcrDisplay {
    ordinal: i32,
    #[serde(flatten)]
    candidate: OcrInput,
}

#[utoipa::path(get, path = "/admin/v1/label-reviews/{id}/ocr/{ordinal}/crop",
    params(("id" = Uuid, Path), ("ordinal" = i32, Path)),
    security(("reviewer_token" = []), ("reviewer_session" = [])),
    responses((status = 200, content(("image/png"))), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody), (status = 503, body = ErrorBody)))]
pub async fn ocr_crop(
    State(state): State<ReviewState>,
    path: Result<Path<(Uuid, i32)>, PathRejection>,
) -> Result<Response, ApiError> {
    let (observation, index) = uuid_path(path)?;
    let (checksum, crop) = labeldiff_storage::ocr::crop_source(
        state.pool.as_ref().ok_or_else(unavailable)?,
        observation,
        index,
    )
    .await?;
    let crop: Crop = serde_json::from_value(crop).map_err(|_| unavailable())?;
    let permit = crate::evidence::IMAGE_WORKERS
        .try_acquire()
        .map_err(|_| unavailable())?;
    let data = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let path = evidence_files::path(&evidence_files::configured_dir(), &checksum, false);
        let image = image::open(path).map_err(|_| unavailable())?;
        if !crop.fits(image.width(), image.height()) {
            return Err(ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_crop",
                "The OCR region is outside the source image",
            ));
        }
        let mut png = std::io::Cursor::new(Vec::new());
        image
            .crop_imm(crop.x, crop.y, crop.width, crop.height)
            .write_to(&mut png, ImageFormat::Png)
            .map_err(|_| unavailable())?;
        Ok(png.into_inner())
    })
    .await
    .map_err(|_| unavailable())??;
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        data,
    )
        .into_response())
}
