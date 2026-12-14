use std::time::SystemTime;

use axum::{
    Extension, Json, Router,
    body::Bytes,
    extract::{
        DefaultBodyLimit, Path, Query, Request, State,
        rejection::{BytesRejection, JsonRejection, PathRejection, QueryRejection},
    },
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use chrono::{DateTime, NaiveDate, Utc};
use labeldiff_domain::{LabelClaims, PackQuantity, SourceTimestamp};
use labeldiff_storage::{
    ObservationInput, PgPool, RecordLabelError, SourceKind,
    contribution::{self, ContributionError, ContributionInput, ContributionRow},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tower_sessions::{MemoryStore, Session, SessionManagerLayer, cookie::SameSite};
use utoipa::{
    IntoParams, Modify, OpenApi, ToSchema,
    openapi::{
        self,
        security::{ApiKey, ApiKeyValue, SecurityScheme},
    },
};
use uuid::Uuid;

use crate::{
    consumer_session::{self, unavailable},
    evidence::{self, AttachedImage, Panel},
    evidence_files,
    http::{ApiError, ErrorBody, query_params, review_body, uuid_path},
    proposal::{hash_json, valid_text},
    review_session,
};

pub fn router(pool: Option<PgPool>) -> Router {
    Router::new()
        .route("/v1/contributions", get(list).post(submit))
        .route("/v1/contributions/{id}", get(detail))
        .route("/v1/contributions/{id}/images/{image}", get(image))
        .layer(DefaultBodyLimit::max(8 * 1024))
        .route(
            "/v1/contributions/{id}/images/panels/{panel}",
            put(upload).layer(DefaultBodyLimit::max(evidence_files::UPLOAD_LIMIT)),
        )
        .route_layer(middleware::from_fn(require_owner))
        .merge(
            Router::new()
                .route("/v1/consumer/accounts", post(consumer_session::register))
                .route(
                    "/v1/consumer/session",
                    post(consumer_session::login).delete(consumer_session::logout),
                )
                .layer(DefaultBodyLimit::max(8 * 1024)),
        )
        .with_state(pool)
        .layer(middleware::from_fn(consumer_session::protect_forms))
        .layer(
            SessionManagerLayer::new(MemoryStore::default())
                .with_name(consumer_session::COOKIE)
                .with_path("/v1")
                .with_secure(false)
                .with_same_site(SameSite::Strict),
        )
        .layer(middleware::from_fn(review_session::no_cache))
}

async fn require_owner(session: Session, mut request: Request, next: Next) -> Response {
    let owner = match consumer_session::owner(&session).await {
        Ok(owner) => owner,
        Err(error) => return error.into_response(),
    };
    request.extensions_mut().insert(owner);
    next.run(request).await
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct NewContribution {
    submission_key: Uuid,
    item_id: Uuid,
    /// Provide the exact reviewed label for a correction request.
    version_id: Option<Uuid>,
    observed_on: Option<NaiveDate>,
    quantity: Option<String>,
    ingredients: Option<Vec<String>>,
    notes: Option<String>,
    consent: bool,
}

#[derive(Serialize, ToSchema)]
struct Submitted {
    id: Uuid,
}

#[derive(Serialize, Deserialize, ToSchema)]
struct ContributionImage {
    id: Uuid,
    panel: Panel,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum ContributionStatus {
    Pending,
    NeedsEvidence,
    Accepted,
    Corrected,
    Closed,
}

#[derive(Serialize, ToSchema)]
struct Contribution {
    id: Uuid,
    item_id: Uuid,
    version_id: Option<Uuid>,
    title: String,
    notes: Option<String>,
    submitted_at: DateTime<Utc>,
    status: ContributionStatus,
    images: Vec<ContributionImage>,
}

impl TryFrom<ContributionRow> for Contribution {
    type Error = ApiError;

    fn try_from(row: ContributionRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            item_id: row.trade_item_id,
            version_id: row.reference_version,
            title: row.title,
            notes: row.notes,
            submitted_at: row.submitted_at,
            status: serde_json::from_value(json!(row.status)).map_err(|_| unavailable())?,
            images: serde_json::from_value(row.images).map_err(|_| unavailable())?,
        })
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
struct ContributionQuery {
    before: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
struct ContributionPage {
    contributions: Vec<Contribution>,
    next: Option<Uuid>,
}

#[utoipa::path(post, path = "/v1/contributions", operation_id = "submit_contribution", request_body = NewContribution,
    security(("consumer_session" = [])),
    responses((status = 201, body = Submitted), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
        (status = 413, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn submit(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    body: Result<Json<NewContribution>, JsonRejection>,
) -> Result<(StatusCode, Json<Submitted>), ApiError> {
    let input = review_body(body)?;
    let prepared = prepare(owner, input)?;
    let id = contribution::submit(pool.as_ref().ok_or_else(unavailable)?, owner, prepared).await?;
    Ok((StatusCode::CREATED, Json(Submitted { id })))
}

fn prepare(owner: Uuid, input: NewContribution) -> Result<ContributionInput, ApiError> {
    if !input.consent {
        return Err(invalid(
            "Confirm permission to submit these label details and private images",
        ));
    }
    if input
        .notes
        .as_ref()
        .is_some_and(|notes| !valid_text(notes, 2048))
    {
        return Err(invalid("Enter a note of up to 2048 bytes"));
    }
    if input.ingredients.as_ref().is_some_and(|list| {
        list.is_empty()
            || list.len() > 128
            || list.iter().any(|ingredient| !valid_text(ingredient, 512))
    }) {
        return Err(invalid(
            "Enter up to 128 ingredients, in label order, one per line",
        ));
    }
    let pack = input
        .quantity
        .as_deref()
        .map(|text| {
            if !valid_text(text, 128) {
                return Err(invalid("Enter a pack quantity such as 350 g or 2 x 50 g"));
            }
            text.parse::<PackQuantity>()
                .map_err(|_| invalid("Enter a pack quantity such as 350 g or 2 x 50 g"))
        })
        .transpose()?;
    if pack.is_none() && input.ingredients.is_none() && input.notes.is_none() {
        return Err(invalid(
            "Include a note, pack quantity or ingredient declaration",
        ));
    }
    let input_hash = hash_json(serde_json::to_value(&input).map_err(|_| unavailable())?);
    let claims = LabelClaims {
        net_quantity: pack,
        ingredients: input.ingredients.clone(),
        ..LabelClaims::default()
    }
    .canonicalize()
    .map_err(|_| invalid("Check the ingredient declaration and pack quantity"))?;
    let mut raw_claims = Vec::new();
    if let Some(quantity) = input.quantity {
        raw_claims.push(("net_quantity".into(), json!(quantity)));
    }
    if let Some(ingredients) = input.ingredients {
        raw_claims.push(("ingredients".into(), json!(ingredients)));
    }
    let observation = ObservationInput {
        record_key: format!("{owner}/{}", input.submission_key),
        revision_key: "submission".into(),
        raw_record_ref: "Consumer label submission".into(),
        source_kind: SourceKind::LabelTranscription,
        category: None,
        observed: input.observed_on.map(SourceTimestamp::Date),
        source_modified_at: None,
        retrieved_at: SystemTime::now().into(),
        evidence: Vec::new(),
        claims: raw_claims,
    };
    Ok(ContributionInput {
        key: input.submission_key,
        item: input.item_id.into(),
        reference_version: input.version_id,
        notes: input.notes.map(|notes| notes.trim().into()),
        input_hash,
        observation,
        claims,
    })
}

#[utoipa::path(get, path = "/v1/contributions", operation_id = "list_contributions", params(ContributionQuery),
    security(("consumer_session" = [])),
    responses((status = 200, body = ContributionPage), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
async fn list(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    query: Result<Query<ContributionQuery>, QueryRejection>,
) -> Result<Json<ContributionPage>, ApiError> {
    let before = query_params(query)?.before;
    let mut rows =
        contribution::owned(pool.as_ref().ok_or_else(unavailable)?, owner, None, before).await?;
    let next = if rows.len() == 21 {
        rows.pop();
        rows.last().map(|row| row.id)
    } else {
        None
    };
    let contributions = rows
        .into_iter()
        .map(Contribution::try_from)
        .collect::<Result<_, _>>()?;
    Ok(Json(ContributionPage {
        contributions,
        next,
    }))
}

#[utoipa::path(get, path = "/v1/contributions/{id}", operation_id = "get_contribution", params(("id" = Uuid, Path)),
    security(("consumer_session" = [])),
    responses((status = 200, body = Contribution), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn detail(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<Contribution>, ApiError> {
    let id = uuid_path(path)?;
    let row = contribution::owned(
        pool.as_ref().ok_or_else(unavailable)?,
        owner,
        Some(id),
        None,
    )
    .await?
    .pop()
    .ok_or(ContributionError::NotFound)?;
    Ok(Json(row.try_into()?))
}

#[utoipa::path(put, path = "/v1/contributions/{id}/images/panels/{panel}", operation_id = "upload_contribution_image",
    params(("id" = Uuid, Path), ("panel" = Panel, Path)), request_body(content(("image/jpeg"), ("image/png"))),
    security(("consumer_session" = [])),
    responses((status = 200, body = AttachedImage), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
        (status = 413, body = ErrorBody), (status = 415, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn upload(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    path: Result<Path<(Uuid, Panel)>, PathRejection>,
    headers: HeaderMap,
    bytes: Result<Bytes, BytesRejection>,
) -> Result<Json<AttachedImage>, ApiError> {
    let (id, panel) = uuid_path(path)?;
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    contribution::assert_open(pool, owner, id).await?;
    let (format, bytes) = evidence::read_upload(headers, bytes)?;
    let checksum = evidence::store_upload(format, bytes).await?;
    let image = contribution::attach_owned_image(pool, owner, id, panel.key(), &checksum).await?;
    Ok(Json(AttachedImage { id: image }))
}

#[utoipa::path(get, path = "/v1/contributions/{id}/images/{image}", operation_id = "get_contribution_image",
    params(("id" = Uuid, Path), ("image" = Uuid, Path)), security(("consumer_session" = [])),
    responses((status = 200, body = Vec<u8>, content_type = "image/png"), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 404, body = ErrorBody), (status = 503, body = ErrorBody)))]
async fn image(
    State(pool): State<Option<PgPool>>,
    Extension(owner): Extension<Uuid>,
    path: Result<Path<(Uuid, Uuid)>, PathRejection>,
) -> Result<Response, ApiError> {
    let (id, image) = uuid_path(path)?;
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    contribution::assert_owned_image(pool, owner, id, image).await?;
    evidence::image_response(Some(pool), Some(id), image).await
}

impl From<ContributionError> for ApiError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::NotFound => Self::new(
                StatusCode::NOT_FOUND,
                "contribution_not_found",
                "Contribution or reviewed label unavailable",
            ),
            ContributionError::ReplayConflict => Self::new(
                StatusCode::CONFLICT,
                "submission_conflict",
                "This submission key was already used",
            ),
            ContributionError::Closed => Self::new(
                StatusCode::CONFLICT,
                "contribution_closed",
                "Review is complete. Start a new contribution to add evidence.",
            ),
            ContributionError::PanelOccupied => Self::new(
                StatusCode::CONFLICT,
                "panel_occupied",
                "An image is already attached for this panel",
            ),
            ContributionError::PackMismatch => invalid(
                "The quantity differs from this pack. Leave quantity blank and describe the difference in the notes.",
            ),
            ContributionError::InvalidLabel(RecordLabelError::InvalidClaim(_)) => {
                invalid("The new label details cannot be combined with the reviewed label")
            }
            _ => unavailable(),
        }
    }
}

fn invalid(message: &'static str) -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "invalid_contribution", message)
}

#[derive(OpenApi)]
#[openapi(paths(consumer_session::register, consumer_session::login, consumer_session::logout, list, submit, detail, upload, image),
    modifiers(&ConsumerAuth))]
pub struct ContributionOpenApi;

struct ConsumerAuth;

impl Modify for ConsumerAuth {
    fn modify(&self, spec: &mut openapi::OpenApi) {
        spec.components
            .get_or_insert_with(Default::default)
            .add_security_scheme(
                "consumer_session",
                SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::new(consumer_session::COOKIE))),
            );
    }
}
