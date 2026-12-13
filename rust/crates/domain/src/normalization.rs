use std::{num::NonZeroU32, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::{DomainError, NonNegativeDecimal, Quantity};

/// Collapse whitespace and lowercase for exact comparison. Keep accents, punctuation and words.
pub fn normalize_name(name: &str) -> String {
    collapse_whitespace(name).to_lowercase()
}

pub(crate) fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// An explicit count of equal quantities, including the single-pack case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackQuantity {
    pub count: NonZeroU32,
    pub each: Quantity,
}

impl PackQuantity {
    pub fn total(self) -> Result<Quantity, DomainError> {
        let decimal = self.each.amount.as_decimal();
        // A 96-bit mantissa multiplied by a u32 fits in u128.
        let mantissa = decimal.mantissa().unsigned_abs() * u128::from(self.count.get());
        Ok(Quantity {
            amount: NonNegativeDecimal::from_exact_parts(mantissa, decimal.scale())?,
            unit: self.each.unit,
        })
    }
}

impl FromStr for PackQuantity {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (count, each) = match value.split_once(['×', 'x', 'X']) {
            Some((count, each)) => {
                let count = count.trim();
                if !count.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err(DomainError::InvalidPackCount);
                }
                let count = count.parse().map_err(|_| DomainError::InvalidPackCount)?;
                (count, each)
            }
            None => (NonZeroU32::MIN, value),
        };
        Ok(Self {
            count,
            each: each.parse()?,
        })
    }
}
