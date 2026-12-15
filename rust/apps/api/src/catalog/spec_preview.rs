use std::{collections::HashMap, time::SystemTime};

use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::{StatusCode, header},
};
use chrono::{DateTime, Utc};
use labeldiff_domain::{
    pricing::Availability,
    purchase_spec::{
        ClaimEvidence, EvaluationReason, EvidenceQuality, IngredientEvidence, ItemEvaluation,
        MatchState, OfferSet, PROTEIN_CLAIM_FIELD, PriceContext, PurchaseSpec, Requirement,
        SaleOffer, VersionEvidence, evaluate_item_with_prices,
    },
};
use labeldiff_storage::{
    CatalogProduct, PgConnection, PgPool, ProductCursor, published_product, search_products,
    spec_preview::{PreviewClaim, PreviewOffer, PreviewVersion, preview_offers, preview_versions},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{Product, unavailable};
use crate::http::{ApiError, ErrorBody, cursor_id};

const DEFAULT_PAGE: u16 = 8;
const MAX_PAGE: u16 = 16;
const MAX_VERSIONS: i64 = 8;
const MAX_OFFERS: i64 = 16;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct PreviewInput {
    spec: PurchaseSpec,
    /// Defaults to 8 candidates.
    #[schema(minimum = 1, maximum = 16)]
    limit: Option<u16>,
    cursor: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct PreviewEntry {
    pub(crate) product: Product,
    pub(crate) evaluation: ItemEvaluation,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct PreviewPage {
    pub(crate) evaluated_at: DateTime<Utc>,
    pub(crate) price_context: Option<PriceContext>,
    pub(crate) candidates: Vec<PreviewEntry>,
    pub(crate) next_cursor: Option<String>,
}

#[utoipa::path(post, path = "/v1/specs/preview", operation_id = "preview_purchase_spec", request_body = PreviewInput,
    responses(
        (status = 200, description = "Bounded published catalog page with label and price explanations", body = PreviewPage),
        (status = 400, description = "Invalid specification or paging parameters", body = ErrorBody),
        (status = 413, description = "Input exceeds 8 KiB", body = ErrorBody),
        (status = 415, description = "Use application/json", body = ErrorBody),
        (status = 503, description = "Catalog unavailable", body = ErrorBody)))]
pub(super) async fn preview(
    State(pool): State<Option<PgPool>>,
    body: Result<Json<PreviewInput>, JsonRejection>,
) -> Result<([(header::HeaderName, &'static str); 1], Json<PreviewPage>), ApiError> {
    let Json(input) = body.map_err(|error| match error.status() {
        StatusCode::PAYLOAD_TOO_LARGE => ApiError::new(
            error.status(),
            "body_too_large",
            "Preview request exceeds 8 KiB",
        ),
        StatusCode::UNSUPPORTED_MEDIA_TYPE => ApiError::new(
            error.status(),
            "unsupported_media_type",
            "Use application/json",
        ),
        _ => ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_specification",
            "Check the allowed rules, their values and the price context",
        ),
    })?;
    let size = input.limit.unwrap_or(DEFAULT_PAGE);
    if !(1..=MAX_PAGE).contains(&size) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_limit",
            "Preview limit must be between 1 and 16",
        ));
    }
    let page = evaluate_preview(
        pool.as_ref().ok_or_else(unavailable)?,
        &input.spec,
        size,
        input.cursor.as_deref(),
    )
    .await?;
    Ok(([(header::CACHE_CONTROL, "private, no-store")], Json(page)))
}

pub(crate) async fn evaluate_preview(
    pool: &PgPool,
    spec: &PurchaseSpec,
    size: u16,
    cursor: Option<&str>,
) -> Result<PreviewPage, ApiError> {
    let category = spec.category();
    let prefix = format!("v1.specs.preview:{}:", category.code());
    let after = cursor_id(cursor, &prefix)?.map(|id| ProductCursor { id, rank: 1 });
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await
        .map_err(|_| unavailable())?;
    let evaluated_at = SystemTime::now().into();
    let mut products = search_products(&mut *tx, None, Some(category), after, i64::from(size) + 1)
        .await
        .map_err(|_| unavailable())?;
    let next_cursor = (products.len() > usize::from(size))
        .then(|| format!("{prefix}{}", products[usize::from(size) - 1].id));
    products.truncate(usize::from(size));
    let mut page = evaluate_products(&mut tx, spec, products, evaluated_at).await?;
    tx.commit().await.map_err(|_| unavailable())?;
    page.next_cursor = next_cursor;
    Ok(page)
}

pub(crate) async fn evaluate_published_item(
    pool: &PgPool,
    spec: &PurchaseSpec,
    item: Uuid,
) -> Result<Option<PreviewPage>, ApiError> {
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await
        .map_err(|_| unavailable())?;
    let evaluated_at = SystemTime::now().into();
    let product = published_product(&mut *tx, item)
        .await
        .map_err(|_| unavailable())?
        .filter(|p| {
            p.categories
                .iter()
                .any(|code| code == spec.category().code())
        });
    let page = match product {
        Some(product) => Some(evaluate_products(&mut tx, spec, vec![product], evaluated_at).await?),
        None => None,
    };
    tx.commit().await.map_err(|_| unavailable())?;
    Ok(page)
}

async fn evaluate_products(
    conn: &mut PgConnection,
    spec: &PurchaseSpec,
    products: Vec<CatalogProduct>,
    evaluated_at: DateTime<Utc>,
) -> Result<PreviewPage, ApiError> {
    let price_context = spec.price_context().filter(|_| {
        spec.requirements()
            .iter()
            .any(|rule| matches!(rule, Requirement::PricePerKg { .. }))
    });
    let items: Vec<_> = products
        .iter()
        .filter(|product| product.active_versions <= MAX_VERSIONS)
        .map(|product| product.id)
        .collect();

    let mut versions: HashMap<Uuid, Vec<PreviewVersion>> = HashMap::new();
    let mut offers: HashMap<Uuid, Vec<SaleOffer>> = HashMap::new();
    if !items.is_empty() {
        for version in preview_versions(&mut *conn, &items, MAX_VERSIONS)
            .await
            .map_err(|_| unavailable())?
        {
            versions.entry(version.item_id).or_default().push(version);
        }
        if let Some(context) = price_context {
            for offer in preview_offers(&mut *conn, &items, context, evaluated_at, MAX_OFFERS + 1)
                .await
                .map_err(|_| unavailable())?
            {
                offers
                    .entry(offer.item_id)
                    .or_default()
                    .push(sale(offer, context)?);
            }
        }
    }
    let candidates = products
        .into_iter()
        .map(|product| {
            let evaluation = if product.active_versions > MAX_VERSIONS {
                ItemEvaluation {
                    state: MatchState::Unknown,
                    reason: EvaluationReason::LabelLimitExceeded,
                    versions: Vec::new(),
                }
            } else {
                let versions = versions
                    .get(&product.id)
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                let labels: Vec<_> = versions
                    .iter()
                    .map(|row| label(row, &product.variant))
                    .collect();
                let item_offers = offers
                    .get(&product.id)
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                let prices = price_context.map(|_| OfferSet {
                    as_of: evaluated_at,
                    offers: item_offers,
                    complete: item_offers.len() as i64 <= MAX_OFFERS,
                });
                evaluate_item_with_prices(spec, &labels, prices)
            };
            PreviewEntry {
                product: product.into(),
                evaluation,
            }
        })
        .collect();
    Ok(PreviewPage {
        evaluated_at,
        price_context: price_context.cloned(),
        candidates,
        next_cursor: None,
    })
}

fn label<'a>(row: &'a PreviewVersion, variant: &'a str) -> VersionEvidence<'a> {
    let mut label = VersionEvidence {
        version_id: row.version_id,
        snapshot: &row.snapshot,
        texture: row
            .identity_observation
            .zip(row.identity_source_kind.as_deref())
            .map(|(id, kind)| {
                (
                    variant,
                    ClaimEvidence {
                        observation_id: id,
                        claim_id: None,
                        quality: quality(kind),
                    },
                )
            }),
        ingredients: None,
        quantity: None,
        protein: None,
    };
    for claim in &row.claims.0 {
        match claim.field.as_str() {
            "ingredients" => {
                label.ingredients = Some(IngredientEvidence {
                    claim: evidence(claim),
                    complete: claim.complete,
                })
            }
            "net_quantity" => label.quantity = Some(evidence(claim)),
            PROTEIN_CLAIM_FIELD => label.protein = Some(evidence(claim)),
            _ => {}
        }
    }
    label
}

fn evidence(claim: &PreviewClaim) -> ClaimEvidence {
    ClaimEvidence {
        observation_id: claim.observation_id,
        claim_id: Some(claim.claim_id),
        quality: quality(&claim.source_kind),
    }
}

fn quality(source_kind: &str) -> EvidenceQuality {
    match source_kind {
        "label_transcription" => EvidenceQuality::ReviewedLabel,
        "source_assertion" => EvidenceQuality::ReviewedSourceAssertion,
        _ => EvidenceQuality::Unreviewed,
    }
}

fn sale(row: PreviewOffer, context: &PriceContext) -> Result<SaleOffer, ApiError> {
    let availability = match row.availability.as_str() {
        "available" => Availability::Available,
        "unavailable" => Availability::Unavailable,
        "unknown" => Availability::Unknown,
        _ => return Err(unavailable()),
    };
    Ok(SaleOffer {
        id: row.id,
        listing_id: row.listing_id,
        retailer: row.retailer,
        observed_at: row.observed_at,
        recorded_at: row.recorded_at,
        market: context.market,
        currency: context.currency,
        location: context.location_scope.clone(),
        amount_paise: u32::try_from(row.amount_paise).map_err(|_| unavailable())?,
        availability,
        conditional: row.conditional,
    })
}
