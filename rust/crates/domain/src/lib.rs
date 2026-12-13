//! Pure domain types and rules for LabelDiff.

mod error;
mod gtin;
mod identity;
mod primitives;
mod quantity;

pub use error::DomainError;
pub use gtin::{Gtin, GtinError};
pub use identity::{BrandId, ProductFamilyId, TradeItemId, VariantId};
pub use primitives::{Currency, Market, Money, NutrientBasis, NutrientReference, Preparation};
pub use primitives::{SourceTimestamp, VerificationStatus};
pub use quantity::{NonNegativeDecimal, Quantity, QuantityUnit};
