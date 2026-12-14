use std::collections::{BTreeMap, BTreeSet};

use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::StatusCode,
};
use labeldiff_domain::{LabelField, NutrientClaim};
use labeldiff_storage::{PgPool, published_product};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::{
    LabelNutrient, LabelPack, VersionSummary, product_missing, reviewed_version, take_snapshot,
    unavailable,
};
use crate::http::{ApiError, ErrorBody, query_params, uuid_path};

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
pub(super) struct DiffQuery {
    before: Uuid,
    after: Uuid,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum VersionRelationship {
    AfterCorrectsBefore,
    BeforeCorrectsAfter,
    Coexisting,
    Undetermined,
}

#[derive(Serialize, ToSchema)]
struct PackChange {
    before: Option<LabelPack>,
    after: Option<LabelPack>,
}

#[derive(Serialize, ToSchema)]
struct IngredientChange {
    before: Option<Vec<String>>,
    after: Option<Vec<String>>,
}

#[derive(Serialize, ToSchema)]
struct NutrientChange {
    field: String,
    before: Option<LabelNutrient>,
    after: Option<LabelNutrient>,
}

#[derive(Serialize, ToSchema)]
pub(super) struct LabelDiff {
    before: VersionSummary,
    after: VersionSummary,
    relationship: VersionRelationship,
    net_quantity: Option<PackChange>,
    ingredients: Option<IngredientChange>,
    nutrients: Vec<NutrientChange>,
}

#[utoipa::path(get, path = "/v1/products/{id}/label-diff", params(("id" = Uuid, Path), DiffQuery),
    responses((status = 200, description = "Material differences between two reviewed labels for the same product", body = LabelDiff),
        (status = 400, description = "Invalid or identical label version IDs", body = ErrorBody),
        (status = 404, description = "Product or reviewed label version unavailable", body = ErrorBody),
        (status = 503, description = "Catalog unavailable", body = ErrorBody)))]
pub(super) async fn label_diff(
    State(pool): State<Option<PgPool>>,
    path: Result<Path<Uuid>, PathRejection>,
    query: Result<Query<DiffQuery>, QueryRejection>,
) -> Result<Json<LabelDiff>, ApiError> {
    let item = uuid_path(path)?;
    let query = query_params(query)?;
    if query.before == query.after {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "same_version",
            "Choose two different label versions",
        ));
    }
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await
        .map_err(|_| unavailable())?;
    published_product(&mut *tx, item)
        .await
        .map_err(|_| unavailable())?
        .ok_or_else(product_missing)?;
    let mut before = reviewed_version(&mut *tx, item, query.before).await?;
    let mut after = reviewed_version(&mut *tx, item, query.after).await?;
    let old = take_snapshot(&mut before)?;
    let new = take_snapshot(&mut after)?;
    tx.commit().await.map_err(|_| unavailable())?;
    let relationship = if after.corrects.contains(&before.id) {
        VersionRelationship::AfterCorrectsBefore
    } else if before.corrects.contains(&after.id) {
        VersionRelationship::BeforeCorrectsAfter
    } else if before.active && after.active {
        VersionRelationship::Coexisting
    } else {
        VersionRelationship::Undetermined
    };
    let fields = old.material_diff(&new);
    let old = old.claims();
    let new = new.claims();
    Ok(Json(LabelDiff {
        before: VersionSummary::from_row(before)?,
        after: VersionSummary::from_row(after)?,
        relationship,
        net_quantity: fields
            .contains(&LabelField::NetQuantity)
            .then(|| PackChange {
                before: old.net_quantity.map(Into::into),
                after: new.net_quantity.map(Into::into),
            }),
        ingredients: fields
            .contains(&LabelField::Ingredients)
            .then(|| IngredientChange {
                before: old.ingredients.clone(),
                after: new.ingredients.clone(),
            }),
        nutrients: if fields.contains(&LabelField::Nutrients) {
            nutrient_changes(&old.nutrients, &new.nutrients)
        } else {
            Vec::new()
        },
    }))
}

fn nutrient_changes(before: &[NutrientClaim], after: &[NutrientClaim]) -> Vec<NutrientChange> {
    let before: BTreeMap<_, _> = before
        .iter()
        .map(|claim| (claim.field_key(), claim))
        .collect();
    let after: BTreeMap<_, _> = after
        .iter()
        .map(|claim| (claim.field_key(), claim))
        .collect();
    let fields: BTreeSet<_> = before.keys().chain(after.keys()).collect();
    fields
        .into_iter()
        .filter_map(|field| {
            let old = before.get(field).copied();
            let new = after.get(field).copied();
            (old != new).then(|| NutrientChange {
                field: field.clone(),
                before: old.cloned().map(Into::into),
                after: new.cloned().map(Into::into),
            })
        })
        .collect()
}
