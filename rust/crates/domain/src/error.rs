use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DomainError {
    #[error("invalid UUID")]
    InvalidId,
    #[error("amount must be an exactly representable plain decimal")]
    InvalidDecimal,
    #[error("amount must be non-negative")]
    NegativeAmount,
    #[error("mass and volume units require density evidence for conversion")]
    IncompatibleUnits,
    #[error("a pack amount is required")]
    MissingQuantity,
    #[error("a quantity unit is required")]
    MissingUnit,
    #[error("the quantity unit must be g, kg, ml, or l")]
    UnsupportedUnit,
    #[error("a pack count must be a positive whole number")]
    InvalidPackCount,
    #[error("the calculated quantity cannot be represented exactly")]
    InexactQuantity,
    #[error(
        "an identity name must be nonempty, contain no NUL, and fit in 512 UTF-8 bytes after normalization"
    )]
    InvalidIdentityName,
    #[error("a label ingredient must contain text")]
    InvalidIngredient,
    #[error("a nutrient code must use ASCII letters, digits, or underscores")]
    InvalidNutrientCode,
    #[error("a nutrient with the same code, unit and basis appears more than once")]
    DuplicateNutrient,
}

impl DomainError {
    /// Stable error code independent of the display message.
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidId => "invalid_id",
            Self::InvalidDecimal => "invalid_decimal",
            Self::NegativeAmount => "negative_amount",
            Self::IncompatibleUnits => "incompatible_units",
            Self::MissingQuantity => "missing_quantity",
            Self::MissingUnit => "missing_unit",
            Self::UnsupportedUnit => "unsupported_unit",
            Self::InvalidPackCount => "invalid_pack_count",
            Self::InexactQuantity => "inexact_quantity",
            Self::InvalidIdentityName => "invalid_identity_name",
            Self::InvalidIngredient => "invalid_ingredient",
            Self::InvalidNutrientCode => "invalid_nutrient_code",
            Self::DuplicateNutrient => "duplicate_nutrient",
        }
    }
}
