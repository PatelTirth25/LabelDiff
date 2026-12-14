use axum::{
    Json, Router,
    extract::{
        DefaultBodyLimit, Path, Query, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::StatusCode,
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use labeldiff_domain::{
    Gtin, LabelSnapshot, NutrientClaim, PackQuantity, Quantity, normalize_name,
};
use labeldiff_storage::{
    CatalogProduct, CatalogVersion, HistoryCursor, PgExecutor, PgPool, ProductCursor,
    PublishedGtin, published_gtin, published_item_exists, published_product, published_versions,
    search_products,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, OpenApi, ToSchema};
use uuid::Uuid;

use crate::{
    http::{ApiError, ErrorBody, invalid_cursor, page_limit, query_params, uuid_path},
    proposal::ApiCategory,
};

const PRODUCT_CURSOR: &str = "v1.products:";
const HISTORY_CURSOR: &str = "v1.history:";

mod comparison;
mod history;
pub(crate) mod spec_preview;

pub fn router(pool: Option<PgPool>) -> Router {
    Router::new()
        .route(
            "/v1/compare",
            post(comparison::compare).layer(DefaultBodyLimit::max(4096)),
        )
        .route("/v1/products", get(search))
        .route("/v1/products/{id}", get(detail))
        .route("/v1/products/by-gtin/{gtin}", get(by_gtin))
        .route("/v1/products/{id}/versions", get(versions))
        .route("/v1/products/{id}/versions/{version_id}", get(version))
        .route("/v1/products/{id}/label-diff", get(history::label_diff))
        .route(
            "/v1/specs/preview",
            post(spec_preview::preview).layer(DefaultBodyLimit::max(8192)),
        )
        .with_state(pool)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
struct SearchQuery {
    query: Option<String>,
    category: Option<ApiCategory>,
    cursor: Option<String>,
    limit: Option<u16>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
struct VersionQuery {
    cursor: Option<String>,
    limit: Option<u16>,
    active_only: Option<bool>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Product {
    pub(crate) id: Uuid,
    brand: String,
    family: String,
    variant: String,
    market: String,
    pack_count: i64,
    each_amount: String,
    each_unit: String,
    #[schema(value_type = Vec<ApiCategory>)]
    categories: Vec<String>,
    active_versions: i64,
    ambiguous: bool,
    gtins: Vec<String>,
    reviewed_label: bool,
}

impl From<CatalogProduct> for Product {
    fn from(row: CatalogProduct) -> Self {
        Self {
            id: row.id,
            brand: row.brand,
            family: row.family,
            variant: row.variant,
            market: row.market,
            pack_count: row.pack_count,
            each_amount: row.each_amount,
            each_unit: row.each_unit,
            categories: row.categories,
            active_versions: row.active_versions,
            ambiguous: row.active_versions > 1,
            gtins: row.gtins,
            reviewed_label: row.reviewed_label,
        }
    }
}

#[derive(Serialize, ToSchema)]
struct ProductsPage {
    products: Vec<Product>,
    next_cursor: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
struct SourceSummary {
    name: String,
    kind: String,
    observed_on: Option<NaiveDate>,
    observed_at: Option<DateTime<Utc>>,
    active: bool,
}

#[derive(Serialize, ToSchema)]
struct VersionSummary {
    id: Uuid,
    recorded_at: DateTime<Utc>,
    active: bool,
    corrects: Vec<Uuid>,
    first_observed_on: Option<NaiveDate>,
    has_undated_observations: bool,
    sources: Vec<SourceSummary>,
}

impl VersionSummary {
    fn from_row(row: CatalogVersion) -> Result<Self, ApiError> {
        Ok(Self {
            id: row.id,
            recorded_at: row.created_at,
            active: row.active,
            corrects: row.corrects,
            first_observed_on: row.first_observed_on,
            has_undated_observations: row.has_undated_observations,
            sources: serde_json::from_value(row.sources).map_err(|_| unavailable())?,
        })
    }
}

#[derive(Serialize, ToSchema)]
struct VersionPage {
    versions: Vec<VersionSummary>,
    next_cursor: Option<String>,
}

#[derive(Serialize, ToSchema)]
struct VersionDetail {
    version: VersionSummary,
    /// Canonical label snapshot and its normalization schema version.
    snapshot: LabelSnapshotDto,
    evidence: Vec<PublishedEvidence>,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct LabelSnapshotDto {
    schema_version: u16,
    claims: LabelClaimsDto,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct LabelClaimsDto {
    net_quantity: Option<LabelPack>,
    ingredients: Option<Vec<String>>,
    nutrients: Vec<LabelNutrient>,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct LabelPack {
    count: u32,
    each: LabelQuantity,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct LabelQuantity {
    amount: String,
    unit: String,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct LabelNutrient {
    code: String,
    value: String,
    unit: String,
    basis: LabelBasis,
}

#[derive(Deserialize, Serialize, ToSchema)]
struct LabelBasis {
    preparation: String,
    reference: String,
}

impl From<Quantity> for LabelQuantity {
    fn from(quantity: Quantity) -> Self {
        Self {
            amount: quantity.amount.into(),
            unit: quantity.unit.symbol().to_owned(),
        }
    }
}

impl From<PackQuantity> for LabelPack {
    fn from(pack: PackQuantity) -> Self {
        Self {
            count: pack.count.get(),
            each: pack.each.into(),
        }
    }
}

impl From<NutrientClaim> for LabelNutrient {
    fn from(claim: NutrientClaim) -> Self {
        Self {
            code: claim.code,
            value: claim.value.into(),
            unit: claim.unit.symbol().to_owned(),
            basis: LabelBasis {
                preparation: claim.basis.preparation.code().to_owned(),
                reference: claim.basis.reference.code().to_owned(),
            },
        }
    }
}

fn take_snapshot(row: &mut CatalogVersion) -> Result<LabelSnapshot, ApiError> {
    serde_json::from_value(row.snapshot.take().ok_or_else(unavailable)?).map_err(|_| unavailable())
}

async fn reviewed_version<'e>(
    executor: impl PgExecutor<'e>,
    item: Uuid,
    version: Uuid,
) -> Result<CatalogVersion, ApiError> {
    published_versions(executor, item, None, 1, Some(version), false)
        .await
        .map_err(|_| unavailable())?
        .pop()
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::NOT_FOUND,
                "version_not_found",
                "Reviewed version not found",
            )
        })
}

#[derive(Deserialize, Serialize, ToSchema)]
struct PublishedEvidence {
    id: Uuid,
    panel: String,
}

#[utoipa::path(get, path = "/v1/products", params(SearchQuery),
    responses((status = 200, description = "Published products", body = ProductsPage),
        (status = 400, description = "Invalid search parameters", body = ErrorBody),
        (status = 503, description = "Catalog unavailable", body = ErrorBody)))]
async fn search(
    State(pool): State<Option<PgPool>>,
    query: Result<Query<SearchQuery>, QueryRejection>,
) -> Result<Json<ProductsPage>, ApiError> {
    let query = query_params(query)?;
    let limit = page_limit(query.limit)?;
    let after = query
        .cursor
        .as_deref()
        .map(decode_product_cursor)
        .transpose()?;
    if query
        .query
        .as_ref()
        .is_some_and(|text| text.len() > 256 || text.contains('\0'))
    {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_search",
            "Search text must fit in 256 UTF-8 bytes",
        ));
    }
    let text = query
        .query
        .as_deref()
        .map(expand_search_aliases)
        .filter(|text| !text.is_empty());
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    let mut rows = search_products(
        pool,
        text.as_deref(),
        query.category.map(Into::into),
        after,
        limit as i64 + 1,
    )
    .await
    .map_err(|_| unavailable())?;
    let next_cursor = (rows.len() > limit).then(|| {
        let row = &rows[limit - 1];
        format!("{PRODUCT_CURSOR}{}:{}", row.search_rank, row.id)
    });
    rows.truncate(limit);
    Ok(Json(ProductsPage {
        products: rows.into_iter().map(Product::from).collect(),
        next_cursor,
    }))
}

#[utoipa::path(get, path = "/v1/products/{id}", params(("id" = Uuid, Path)),
    responses((status = 200, description = "Published product", body = Product),
        (status = 400, description = "Invalid product ID", body = ErrorBody),
        (status = 404, description = "Product unavailable", body = ErrorBody),
        (status = 503, description = "Catalog unavailable", body = ErrorBody)))]
async fn detail(
    State(pool): State<Option<PgPool>>,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<Product>, ApiError> {
    let item = uuid_path(path)?;
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    product(pool, item).await
}

#[utoipa::path(get, path = "/v1/products/by-gtin/{gtin}", params(("gtin" = String, Path)),
    responses((status = 200, description = "Published barcode match", body = Product),
        (status = 400, description = "Invalid GTIN", body = ErrorBody),
        (status = 404, description = "Published barcode match unavailable", body = ErrorBody),
        (status = 409, description = "Barcode under identity review", body = ErrorBody),
        (status = 503, description = "Catalog unavailable", body = ErrorBody)))]
async fn by_gtin(
    State(pool): State<Option<PgPool>>,
    path: Result<Path<String>, PathRejection>,
) -> Result<Json<Product>, ApiError> {
    let invalid = |code| {
        ApiError::new(
            StatusCode::BAD_REQUEST,
            code,
            "GTIN must have a valid length and check digit",
        )
    };
    let Path(raw) = path.map_err(|_| invalid("invalid_gtin"))?;
    let gtin = raw.parse::<Gtin>().map_err(|error| invalid(error.code()))?;
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    match published_gtin(pool, gtin.canonical())
        .await
        .map_err(|_| unavailable())?
    {
        PublishedGtin::Item(id) => product(pool, id).await,
        PublishedGtin::Missing => Err(product_missing()),
        PublishedGtin::Ambiguous => Err(ApiError::new(
            StatusCode::CONFLICT,
            "gtin_conflict",
            "Barcode is under identity review",
        )),
    }
}

async fn product(pool: &PgPool, id: Uuid) -> Result<Json<Product>, ApiError> {
    let row = published_product(pool, id)
        .await
        .map_err(|_| unavailable())?
        .ok_or_else(product_missing)?;
    Ok(Json(row.into()))
}

#[utoipa::path(get, path = "/v1/products/{id}/versions", params(("id" = Uuid, Path), VersionQuery),
    responses((status = 200, description = "Reviewed label history", body = VersionPage),
        (status = 400, description = "Invalid path, limit or cursor", body = ErrorBody),
        (status = 404, description = "Product unavailable", body = ErrorBody),
        (status = 503, description = "Catalog unavailable", body = ErrorBody)))]
async fn versions(
    State(pool): State<Option<PgPool>>,
    path: Result<Path<Uuid>, PathRejection>,
    query: Result<Query<VersionQuery>, QueryRejection>,
) -> Result<Json<VersionPage>, ApiError> {
    let item = uuid_path(path)?;
    let query = query_params(query)?;
    let limit = page_limit(query.limit)?;
    let before = query
        .cursor
        .as_deref()
        .map(decode_history_cursor)
        .transpose()?;
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    if !published_item_exists(pool, item)
        .await
        .map_err(|_| unavailable())?
    {
        return Err(product_missing());
    }
    let mut rows = published_versions(
        pool,
        item,
        before,
        limit as i64 + 1,
        None,
        query.active_only.unwrap_or(false),
    )
    .await
    .map_err(|_| unavailable())?;
    let next_cursor = (rows.len() > limit).then(|| {
        let row = &rows[limit - 1];
        format!(
            "{HISTORY_CURSOR}{}:{}",
            row.created_at.timestamp_micros(),
            row.id
        )
    });
    rows.truncate(limit);
    let versions = rows
        .into_iter()
        .map(VersionSummary::from_row)
        .collect::<Result<_, _>>()?;
    Ok(Json(VersionPage {
        versions,
        next_cursor,
    }))
}

#[utoipa::path(get, path = "/v1/products/{id}/versions/{version_id}", params(("id" = Uuid, Path), ("version_id" = Uuid, Path)),
    responses((status = 200, description = "Reviewed label snapshot", body = VersionDetail),
        (status = 400, description = "Invalid path ID", body = ErrorBody),
        (status = 404, description = "Reviewed version unavailable", body = ErrorBody),
        (status = 503, description = "Catalog unavailable", body = ErrorBody)))]
async fn version(
    State(pool): State<Option<PgPool>>,
    path: Result<Path<(Uuid, Uuid)>, PathRejection>,
) -> Result<Json<VersionDetail>, ApiError> {
    let (item, version) = uuid_path(path)?;
    let pool = pool.as_ref().ok_or_else(unavailable)?;
    let mut row = reviewed_version(pool, item, version).await?;
    let snapshot = serde_json::from_value(row.snapshot.take().ok_or_else(unavailable)?)
        .map_err(|_| unavailable())?;
    let evidence =
        serde_json::from_value(std::mem::take(&mut row.evidence)).map_err(|_| unavailable())?;
    Ok(Json(VersionDetail {
        version: VersionSummary::from_row(row)?,
        snapshot,
        evidence,
    }))
}

fn expand_search_aliases(query: &str) -> String {
    format!(" {} ", normalize_name(query))
        .replace(" groundnut butter ", " peanut butter ")
        .replace(" proteinbar ", " protein bar ")
        .replace(" protein bars ", " protein bar ")
        .trim()
        .to_owned()
}

fn decode_product_cursor(cursor: &str) -> Result<ProductCursor, ApiError> {
    let cursor = cursor
        .strip_prefix(PRODUCT_CURSOR)
        .ok_or_else(invalid_cursor)?;
    // UUID-only cursors came from the exact-search ranking before typo matching was added.
    let (rank, id) = match cursor.split_once(':') {
        Some(("1", id)) => (1, id),
        Some(("0", id)) => (0, id),
        Some(_) => return Err(invalid_cursor()),
        None => (1, cursor),
    };
    Ok(ProductCursor {
        rank,
        id: id.parse().map_err(|_| invalid_cursor())?,
    })
}

fn decode_history_cursor(cursor: &str) -> Result<HistoryCursor, ApiError> {
    let (time, id) = cursor
        .strip_prefix(HISTORY_CURSOR)
        .and_then(|raw| raw.split_once(':'))
        .ok_or_else(invalid_cursor)?;
    let time = time
        .parse()
        .ok()
        .and_then(DateTime::from_timestamp_micros)
        .ok_or_else(invalid_cursor)?;
    let id = id.parse().map_err(|_| invalid_cursor())?;
    Ok(HistoryCursor { time, id })
}

fn product_missing() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        "product_not_found",
        "Published product not found",
    )
}

fn unavailable() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "catalog_unavailable",
        "Catalog storage is unavailable",
    )
}

#[derive(OpenApi)]
#[openapi(paths(
    search,
    detail,
    by_gtin,
    versions,
    version,
    comparison::compare,
    history::label_diff,
    spec_preview::preview
))]
pub struct CatalogOpenApi;
