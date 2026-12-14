use std::str::FromStr;

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::DomainError;

/// Exact, non-negative amount. Serde reads and writes base-ten strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "openapi", schema(value_type = String))]
#[serde(try_from = "String", into = "String")]
pub struct NonNegativeDecimal(Decimal);

impl NonNegativeDecimal {
    pub const fn as_decimal(self) -> Decimal {
        self.0
    }

    pub(crate) fn from_exact_parts(
        mut mantissa: u128,
        mut scale: u32,
    ) -> Result<Self, DomainError> {
        while scale > 0 && mantissa.is_multiple_of(10) {
            mantissa /= 10;
            scale -= 1;
        }
        let mantissa = i128::try_from(mantissa).map_err(|_| DomainError::InexactQuantity)?;
        Decimal::try_from_i128_with_scale(mantissa, scale)
            .map(Self)
            .map_err(|_| DomainError::InexactQuantity)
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
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Gram => "g",
            Self::Kilogram => "kg",
            Self::Milliliter => "ml",
            Self::Liter => "l",
        }
    }

    pub const fn base_unit(self) -> Self {
        match self {
            Self::Gram | Self::Kilogram => Self::Gram,
            Self::Milliliter | Self::Liter => Self::Milliliter,
        }
    }

    /// Check that conversion can use a unit ratio alone.
    pub fn require_compatible(self, target: Self) -> Result<(), DomainError> {
        if self.base_unit() == target.base_unit() {
            Ok(())
        } else {
            Err(DomainError::IncompatibleUnits)
        }
    }
}

impl FromStr for QuantityUnit {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "g" => Ok(Self::Gram),
            "kg" => Ok(Self::Kilogram),
            "ml" => Ok(Self::Milliliter),
            "l" => Ok(Self::Liter),
            "" => Err(DomainError::MissingUnit),
            _ => Err(DomainError::UnsupportedUnit),
        }
    }
}

/// A known amount and unit. Use `Option<Quantity>` when the amount is unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quantity {
    pub amount: NonNegativeDecimal,
    pub unit: QuantityUnit,
}

impl Quantity {
    pub fn convert_to(self, unit: QuantityUnit) -> Result<Self, DomainError> {
        self.unit.require_compatible(unit)?;
        if self.unit == unit {
            return Ok(self);
        }

        let decimal = self.amount.as_decimal();
        let mantissa = decimal.mantissa().unsigned_abs();
        let scale = decimal.scale();
        let amount = if unit == unit.base_unit() {
            // Multiplying the 96-bit mantissa by 1,000 fits in u128.
            NonNegativeDecimal::from_exact_parts(mantissa * 1_000, scale)?
        } else {
            NonNegativeDecimal::from_exact_parts(mantissa, scale + 3)?
        };
        Ok(Self { amount, unit })
    }
}

impl FromStr for Quantity {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let value = value.trim();
        if value.is_empty() {
            return Err(DomainError::MissingQuantity);
        }
        let unit_start = value
            .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+')))
            .unwrap_or(value.len());
        let (amount, unit) = value.split_at(unit_start);
        Ok(Self {
            amount: amount.parse()?,
            unit: unit.trim_start().parse()?,
        })
    }
}
