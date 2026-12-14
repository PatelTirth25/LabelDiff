use std::collections::BTreeMap;

use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{PathRejection, QueryRejection},
    },
};
use chrono::{DateTime, NaiveDate, Utc};
use labeldiff_domain::{LabelField, LabelSnapshot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    http::{ApiError, ErrorBody, query_params, uuid_path},
    review::{ReviewState, unavailable},
};

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
pub struct LabelReviewQuery {
    compare: Option<Uuid>,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct ClaimEvidence {
    reference: String,
    media_type: String,
    rights: String,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct FieldReview {
    field: String,
    raw: Value,
    observation_id: Uuid,
    record_ref: String,
    evidence: Vec<ClaimEvidence>,
    #[serde(default)]
    normalized: Value,
    #[serde(default)]
    previous: Value,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct ReviewEvent {
    action: String,
    reviewer: String,
    reason: String,
    recorded_at: DateTime<Utc>,
    replaces_observation_id: Option<Uuid>,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct PriorObservation {
    observation_id: Uuid,
    version_id: Uuid,
    recorded_at: DateTime<Utc>,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct PreviousField {
    field: String,
    value: Value,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct ContributionReview {
    notes: Option<String>,
    reference_observation_id: Option<Uuid>,
    consent_version: i32,
}

#[derive(Deserialize, Serialize, ToSchema)]
pub struct LabelReviewDetail {
    id: Uuid,
    version_id: Option<Uuid>,
    source: String,
    source_kind: String,
    raw_record_ref: String,
    observed_on: Option<NaiveDate>,
    observed_at: Option<DateTime<Utc>>,
    publication_hold: Option<String>,
    contribution: Option<ContributionReview>,
    decision: Option<ReviewEvent>,
    partial_flag: Option<ReviewEvent>,
    claims: Vec<FieldReview>,
    comparisons: Vec<PriorObservation>,
    #[serde(default)]
    changed_fields: Vec<String>,
    #[serde(default)]
    previous_only: Vec<PreviousField>,
    #[serde(default)]
    images: Vec<crate::evidence::EvidenceImage>,
    #[serde(default)]
    ocr_candidates: Vec<crate::ocr_review::OcrDisplay>,
}

#[utoipa::path(get, path = "/admin/v1/label-reviews/{id}", params(("id" = Uuid, Path), LabelReviewQuery),
    operation_id = "label_review_detail",
    security(("reviewer_token" = []), ("reviewer_session" = [])),
    responses((status = 200, body = LabelReviewDetail), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody), (status = 404, body = ErrorBody), (status = 503, body = ErrorBody)))]
pub async fn detail(
    State(state): State<ReviewState>,
    path: Result<Path<Uuid>, PathRejection>,
    query: Result<Query<LabelReviewQuery>, QueryRejection>,
) -> Result<Json<LabelReviewDetail>, ApiError> {
    let id = uuid_path(path)?;
    let query = query_params(query)?;
    let pool = state.pool.as_ref().ok_or_else(unavailable)?;
    let row = labeldiff_storage::label_review(pool, id, query.compare).await?;
    let mut detail: LabelReviewDetail =
        serde_json::from_value(row.details).map_err(|_| unavailable())?;
    let mut normalized = BTreeMap::new();
    let mut previous = BTreeMap::new();
    if let Some(snapshot) = row.snapshot.as_deref() {
        normalized = fields(snapshot);
        if let Some(comparison) = row.comparison.as_deref() {
            detail.changed_fields = comparison
                .material_diff(snapshot)
                .into_iter()
                .map(|field| {
                    match field {
                        LabelField::NetQuantity => "Net quantity",
                        LabelField::Ingredients => "Ingredients",
                        LabelField::Nutrients => "Nutrition",
                    }
                    .to_owned()
                })
                .collect();
            previous = fields(comparison);
        }
    }
    for claim in &mut detail.claims {
        claim.normalized = normalized.remove(&claim.field).unwrap_or_default();
        claim.previous = previous.remove(&claim.field).unwrap_or_default();
    }
    detail.previous_only = previous
        .into_iter()
        .filter_map(|(field, value)| (!value.is_null()).then_some(PreviousField { field, value }))
        .collect();
    detail.images =
        serde_json::from_value(labeldiff_storage::evidence::list_images(pool, id).await?)
            .map_err(|_| unavailable())?;
    detail.ocr_candidates = labeldiff_storage::ocr::candidates(pool, id)
        .await?
        .into_iter()
        .map(serde_json::from_value)
        .collect::<Result<_, _>>()
        .map_err(|_| unavailable())?;
    Ok(Json(detail))
}

fn fields(snapshot: &LabelSnapshot) -> BTreeMap<String, Value> {
    let claims = snapshot.claims();
    let mut fields = BTreeMap::from([
        ("ingredients".into(), json!(claims.ingredients)),
        ("net_quantity".into(), json!(claims.net_quantity)),
    ]);
    fields.extend(
        claims
            .nutrients
            .iter()
            .map(|claim| (claim.field_key(), json!(claim))),
    );
    fields
}
