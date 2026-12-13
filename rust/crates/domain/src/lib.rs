//! Pure domain types and rules for LabelDiff.

mod error;
mod gtin;
mod identity;
mod label;
mod normalization;
mod primitives;
mod quantity;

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
