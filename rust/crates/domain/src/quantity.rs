use std::str::FromStr;

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::DomainError;

/// Exact, non-negative amount. Serde reads and writes base-ten strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct NonNegativeDecimal(Decimal);

impl NonNegativeDecimal {
    pub const fn as_decimal(self) -> Decimal {
        self.0
    }
}

impl TryFrom<Decimal> for NonNegativeDecimal {
    type Error = DomainError;

    fn try_from(value: Decimal) -> Result<Self, Self::Error> {
        if value < Decimal::ZERO {
            return Err(DomainError::NegativeAmount);
        }
        Ok(Self(value))
    }
}

impl FromStr for NonNegativeDecimal {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let magnitude = value.strip_prefix('-').unwrap_or(value);
        let is_plain_decimal = match magnitude.split_once('.') {
            Some((whole, fraction)) => is_digits(whole) && is_digits(fraction),
            None => is_digits(magnitude),
        };
        if !is_plain_decimal {
            return Err(DomainError::InvalidDecimal);
        }
        let decimal = Decimal::from_str_exact(value).map_err(|_| DomainError::InvalidDecimal)?;
        Self::try_from(decimal)
    }
}

fn is_digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

impl TryFrom<String> for NonNegativeDecimal {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl From<NonNegativeDecimal> for String {
    fn from(value: NonNegativeDecimal) -> Self {
        value.0.normalize().to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuantityUnit {
    #[serde(rename = "g")]
    Gram,
    #[serde(rename = "kg")]
    Kilogram,
    #[serde(rename = "ml")]
    Milliliter,
    #[serde(rename = "l")]
    Liter,
}

impl QuantityUnit {
    /// Check that conversion can use a unit ratio alone.
    pub fn require_compatible(self, target: Self) -> Result<(), DomainError> {
        use QuantityUnit::{Gram, Kilogram, Liter, Milliliter};

        match (self, target) {
            (Gram | Kilogram, Gram | Kilogram) | (Milliliter | Liter, Milliliter | Liter) => Ok(()),
            _ => Err(DomainError::IncompatibleUnits),
        }
    }
}

/// A known amount and unit. Use `Option<Quantity>` when the amount is unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quantity {
    pub amount: NonNegativeDecimal,
    pub unit: QuantityUnit,
}
