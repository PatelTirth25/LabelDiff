//! Hard requirements and deterministic evaluation of reviewed label evidence.

mod evaluator;
mod taxonomy;
mod unit_price;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Currency, Market, NonNegativeDecimal, ProductCategory, pricing::LocationScope};

pub use evaluator::{
    ClaimEvidence, Evaluation, EvaluationReason, EvidenceQuality, IngredientEvidence,
    ItemEvaluation, MatchState, RuleResult, RuleValue, VersionEvidence, evaluate_item,
    evaluate_item_with_prices, evaluate_version,
};
pub use taxonomy::{
    INGREDIENT_TAXONOMY_VERSION, IngredientPresence, IngredientTerm, listed_ingredient,
};
pub use unit_price::{
    OfferSet, PriceEvidence, SaleOffer, UnitPriceAssessment, evaluate_unit_price,
};

pub const SPEC_SCHEMA_VERSION: u16 = 1;
pub const MAX_PRICE_PER_KG_PAISE: u32 = 100_000_000;
pub const PROTEIN_CLAIM_FIELD: &str = "nutrient:protein:g:as_sold:per_100g";
const MAX_REQUIREMENTS: usize = 12;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SpecError {
    #[error("unsupported purchase specification schema version")]
    SchemaVersion,
    #[error("specification name must contain 1 to 128 bytes of text")]
    InvalidName,
    #[error("specification must contain one to twelve requirements")]
    RuleCount,
    #[error(
        "requirement IDs must be distinct, 1 to 32 characters, using ASCII letters, digits, underscores or hyphens"
    )]
    RuleId,
    #[error("texture is supported for peanut butter only")]
    UnsupportedCategory,
    #[error(
        "protein threshold must be between 0 and 100 g per 100 g with at most three decimal places"
    )]
    ProteinRange,
    #[error("budget must be between 1 and 100000000 paise per kg")]
    BudgetRange,
    #[error("a budget requirement needs a price context")]
    MissingPriceContext,
    #[error("price context must have a valid India location and an age of 1 to 30 days")]
    InvalidPriceContext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Texture {
    Crunchy,
    Smooth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum EqualityOperator {
    Eq,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum LimitOperator {
    Lte,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ThresholdOperator {
    Gte,
    Lte,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "field", deny_unknown_fields)]
pub enum Requirement {
    #[serde(rename = "variant.texture")]
    Texture {
        id: String,
        op: EqualityOperator,
        value: Texture,
    },
    #[serde(rename = "nutrition.protein_per_100g_g")]
    Protein {
        id: String,
        op: ThresholdOperator,
        value: NonNegativeDecimal,
    },
    #[serde(rename = "ingredients.listed_added_sugar")]
    ListedAddedSugar {
        id: String,
        op: EqualityOperator,
        value: bool,
    },
    #[serde(rename = "ingredients.listed_palm_oil")]
    ListedPalmOil {
        id: String,
        op: EqualityOperator,
        value: bool,
    },
    #[serde(rename = "price.per_kg_paise")]
    PricePerKg {
        id: String,
        op: LimitOperator,
        #[cfg_attr(feature = "openapi", schema(minimum = 1, maximum = 100000000))]
        value: u32,
    },
}

impl Requirement {
    pub fn id(&self) -> &str {
        match self {
            Self::Texture { id, .. }
            | Self::Protein { id, .. }
            | Self::ListedAddedSugar { id, .. }
            | Self::ListedPalmOil { id, .. }
            | Self::PricePerKg { id, .. } => id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct PriceContext {
    pub currency: Currency,
    pub market: Market,
    pub location_scope: LocationScope,
    #[cfg_attr(feature = "openapi", schema(minimum = 1, maximum = 30))]
    pub max_age_days: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(try_from = "SpecInput", deny_unknown_fields)]
pub struct PurchaseSpec {
    #[cfg_attr(feature = "openapi", schema(minimum = 1, maximum = 1))]
    schema_version: u16,
    name: String,
    category: ProductCategory,
    #[cfg_attr(feature = "openapi", schema(min_items = 1, max_items = 12))]
    requirements: Vec<Requirement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    price_context: Option<PriceContext>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpecInput {
    schema_version: u16,
    name: String,
    category: ProductCategory,
    requirements: Vec<Requirement>,
    price_context: Option<PriceContext>,
}

impl PurchaseSpec {
    pub fn new(
        name: String,
        category: ProductCategory,
        requirements: Vec<Requirement>,
        mut price_context: Option<PriceContext>,
    ) -> Result<Self, SpecError> {
        let name = name.trim();
        if name.is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
            return Err(SpecError::InvalidName);
        }
        if !(1..=MAX_REQUIREMENTS).contains(&requirements.len()) {
            return Err(SpecError::RuleCount);
        }
        if let Some(context) = &mut price_context {
            if !(1..=30).contains(&context.max_age_days) {
                return Err(SpecError::InvalidPriceContext);
            }
            context.location_scope = context
                .location_scope
                .normalized()
                .map_err(|_| SpecError::InvalidPriceContext)?;
        }
        let mut ids = HashSet::with_capacity(requirements.len());
        for requirement in &requirements {
            let id = requirement.id();
            if id.is_empty()
                || id.len() > 32
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                || !ids.insert(id)
            {
                return Err(SpecError::RuleId);
            }
            validate_requirement(requirement, category, price_context.is_some())?;
        }
        Ok(Self {
            schema_version: SPEC_SCHEMA_VERSION,
            name: name.into(),
            category,
            requirements,
            price_context,
        })
    }

    pub fn requirements(&self) -> &[Requirement] {
        &self.requirements
    }

    pub const fn category(&self) -> ProductCategory {
        self.category
    }

    pub fn price_context(&self) -> Option<&PriceContext> {
        self.price_context.as_ref()
    }
}

impl TryFrom<SpecInput> for PurchaseSpec {
    type Error = SpecError;

    fn try_from(input: SpecInput) -> Result<Self, Self::Error> {
        if input.schema_version != SPEC_SCHEMA_VERSION {
            return Err(SpecError::SchemaVersion);
        }
        Self::new(
            input.name,
            input.category,
            input.requirements,
            input.price_context,
        )
    }
}

fn validate_requirement(
    requirement: &Requirement,
    category: ProductCategory,
    has_price_context: bool,
) -> Result<(), SpecError> {
    match requirement {
        Requirement::Texture { .. } if category != ProductCategory::PeanutButter => {
            Err(SpecError::UnsupportedCategory)
        }
        Requirement::Protein { value, .. }
            if value.as_decimal() > 100.into() || value.as_decimal().scale() > 3 =>
        {
            Err(SpecError::ProteinRange)
        }
        Requirement::PricePerKg { value, .. } if !(1..=MAX_PRICE_PER_KG_PAISE).contains(value) => {
            Err(SpecError::BudgetRange)
        }
        Requirement::PricePerKg { .. } if !has_price_context => Err(SpecError::MissingPriceContext),
        _ => Ok(()),
    }
}
