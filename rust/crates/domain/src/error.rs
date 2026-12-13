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
}

impl DomainError {
    /// Stable error code independent of the display message.
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidId => "invalid_id",
            Self::InvalidDecimal => "invalid_decimal",
            Self::NegativeAmount => "negative_amount",
            Self::IncompatibleUnits => "incompatible_units",
        }
    }
}
