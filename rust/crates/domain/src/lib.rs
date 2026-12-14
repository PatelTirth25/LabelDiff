//! Pure domain types and rules for LabelDiff.

mod comparison;
mod error;
mod gtin;
mod identity;
mod label;
mod normalization;
pub mod pricing;
mod primitives;
pub mod purchase_spec;
mod quantity;

pub use comparison::{
    ComparisonUnknown, ComparisonValues, comparison_values, nutrients_for_comparison,
};
pub use error::DomainError;
pub use gtin::{Gtin, GtinError};
pub use identity::{
    BrandId, IdentityConflictId, ProductFamilyId, TradeItemId, TradeItemIdentity, VariantId,
};
pub use label::{LabelClaims, LabelField, LabelSnapshot, NutrientClaim, NutrientUnit};
pub use normalization::{PackQuantity, normalize_name};
pub use primitives::ProductCategory;
pub use primitives::{Currency, Market, Money, NutrientBasis, NutrientReference, Preparation};
pub use primitives::{SourceTimestamp, VerificationStatus};
pub use quantity::{NonNegativeDecimal, Quantity, QuantityUnit};
