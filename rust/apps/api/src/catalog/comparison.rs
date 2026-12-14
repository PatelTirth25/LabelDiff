use std::collections::{BTreeMap, HashSet};

use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
};
use labeldiff_domain::{
    ComparisonUnknown, Currency, Money, NonNegativeDecimal, comparison_values,
    nutrients_for_comparison,
};
use labeldiff_storage::{PgPool, published_product};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    LabelBasis, LabelNutrient, LabelQuantity, Product, VersionSummary, product_missing,
    reviewed_version, take_snapshot, unavailable,
};
use crate::http::{ApiError, ErrorBody};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct Selection {
    item_id: Uuid,
    version_id: Uuid,
    /// Optional shopper-entered price for the selected pack in INR.
    #[schema(max_length = 11, pattern = "^[0-9]+(\\.[0-9]{1,2})?$")]
    price_inr: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct CompareInput {
    #[schema(min_items = 2, max_items = 4)]
    selections: Vec<Selection>,
}

#[derive(Serialize, ToSchema)]
struct Metric {
    amount: Option<String>,
    unknown_reason: Option<&'static str>,
}

impl From<Result<NonNegativeDecimal, ComparisonUnknown>> for Metric {
    fn from(result: Result<NonNegativeDecimal, ComparisonUnknown>) -> Self {
        match result {
            Ok(amount) => Self {
                amount: Some(amount.into()),
                unknown_reason: None,
            },
            Err(reason) => Self {
                amount: None,
                unknown_reason: Some(reason.code()),
            },
        }
    }
}

#[derive(Serialize, ToSchema)]
struct ComparisonEntry {
    product: Product,
    version: VersionSummary,
    net_quantity: Option<LabelQuantity>,
    ingredients: Option<Vec<String>>,
    entered_price_inr: Option<String>,
    protein_g_per_pack: Metric,
    cost_inr_per_protein_g: Metric,
}

#[derive(Serialize, ToSchema)]
struct ComparisonNutrient {
    code: String,
    unit: String,
    basis: LabelBasis,
    /// One value per selection, in request order. Null means no comparable declaration.
    amounts: Vec<Option<String>>,
}

#[derive(Serialize, ToSchema)]
pub(super) struct Comparison {
    entries: Vec<ComparisonEntry>,
    nutrients: Vec<ComparisonNutrient>,
}

#[utoipa::path(post, path = "/v1/compare", request_body = CompareInput,
    responses((status = 200, description = "Comparison of reviewed label snapshots", body = Comparison),
        (status = 400, description = "Invalid selections or price", body = ErrorBody),
        (status = 404, description = "Selected product or label version unavailable", body = ErrorBody),
        (status = 413, description = "Request body exceeds 4 KiB", body = ErrorBody),
        (status = 415, description = "Use application/json", body = ErrorBody),
        (status = 503, description = "Catalog unavailable", body = ErrorBody)))]
pub(super) async fn compare(
    State(pool): State<Option<PgPool>>,
    body: Result<Json<CompareInput>, JsonRejection>,
) -> Result<Json<Comparison>, ApiError> {
    let Json(input) = body.map_err(|error| match error.status() {
        StatusCode::PAYLOAD_TOO_LARGE => ApiError::new(
            error.status(),
            "body_too_large",
            "Comparison request exceeds 4 KiB",
        ),
        StatusCode::UNSUPPORTED_MEDIA_TYPE => ApiError::new(
            error.status(),
            "unsupported_media_type",
            "Use application/json",
        ),
        _ => bad_comparison("Comparison request body is invalid"),
    })?;
    let count = input.selections.len();
    if !(2..=4).contains(&count) {
        return Err(bad_comparison("Choose two to four label versions"));
    }
    let mut seen = HashSet::with_capacity(count);
    let mut selections = Vec::with_capacity(count);
    for selection in input.selections {
        if !seen.insert((selection.item_id, selection.version_id)) {
            return Err(bad_comparison("Choose each label version once"));
        }
        let price = selection
            .price_inr
            .as_deref()
            .map(parse_price)
            .transpose()?;
        selections.push((selection, price));
    }
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await
        .map_err(|_| unavailable())?;
    let mut entries = Vec::with_capacity(count);
    let mut nutrients = BTreeMap::new();
    for (index, (selection, price)) in selections.into_iter().enumerate() {
        let product = published_product(&mut *tx, selection.item_id)
            .await
            .map_err(|_| unavailable())?
            .ok_or_else(product_missing)?;
        let mut version =
            reviewed_version(&mut *tx, selection.item_id, selection.version_id).await?;
        let snapshot = take_snapshot(&mut version)?;
        let values = comparison_values(&snapshot, price);
        for (key, claim) in nutrients_for_comparison(&snapshot) {
            let LabelNutrient {
                code,
                value,
                unit,
                basis,
            } = claim.into();
            nutrients
                .entry(key)
                .or_insert_with(|| ComparisonNutrient {
                    code,
                    unit,
                    basis,
                    amounts: vec![None; count],
                })
                .amounts[index] = Some(value);
        }
        entries.push(ComparisonEntry {
            product: product.into(),
            version: VersionSummary::from_row(version)?,
            ingredients: snapshot.claims().ingredients.clone(),
            net_quantity: values.net_quantity.map(Into::into),
            entered_price_inr: price
                .map(|price| format!("{}.{:02}", price.minor_units / 100, price.minor_units % 100)),
            protein_g_per_pack: values.protein_g_per_pack.into(),
            cost_inr_per_protein_g: values.cost_inr_per_protein_g.into(),
        });
    }
    tx.commit().await.map_err(|_| unavailable())?;
    Ok(Json(Comparison {
        entries,
        nutrients: nutrients.into_values().collect(),
    }))
}

fn parse_price(raw: &str) -> Result<Money, ApiError> {
    let invalid =
        || bad_comparison("Enter a non-negative INR pack price with up to two decimal places");
    let (whole, fraction) = raw.split_once('.').unwrap_or((raw, "00"));
    if raw.len() > 11
        || whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || !(1..=2).contains(&fraction.len())
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(invalid());
    }
    let fraction_paise =
        fraction.parse::<u32>().map_err(|_| invalid())? * if fraction.len() == 1 { 10 } else { 1 };
    let paise = whole
        .parse::<u32>()
        .ok()
        .and_then(|rupees| rupees.checked_mul(100))
        .and_then(|paise| paise.checked_add(fraction_paise))
        .ok_or_else(invalid)?;
    Ok(Money {
        currency: Currency::Inr,
        minor_units: u64::from(paise),
    })
}

fn bad_comparison(message: &'static str) -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "invalid_comparison", message)
}
