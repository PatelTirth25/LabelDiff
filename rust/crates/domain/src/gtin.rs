use std::{
    hash::{Hash, Hasher},
    str::FromStr,
};

use serde::{Deserialize, Serialize, Serializer};
use thiserror::Error;

/// A structurally validated GTIN with its submitted string and 14-digit key.
/// Equality and hashing use the key so zero-padded inputs identify the same value.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
pub struct Gtin {
    original: String,
    canonical: String,
}

impl Gtin {
    pub fn original(&self) -> &str {
        &self.original
    }

    pub fn canonical(&self) -> &str {
        &self.canonical
    }
}

impl FromStr for Gtin {
    type Err = GtinError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if !matches!(value.len(), 8 | 12 | 13 | 14) {
            return Err(GtinError::InvalidLength);
        }
        if !value.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(GtinError::NonDigit);
        }

        let sum: u32 = value
            .bytes()
            .rev()
            .enumerate()
            .map(|(index, digit)| {
                // Starting at the check digit, the weights alternate 1 and 3.
                let weight = if index.is_multiple_of(2) { 1 } else { 3 };
                u32::from(digit - b'0') * weight
            })
            .sum();
        if !sum.is_multiple_of(10) {
            return Err(GtinError::InvalidCheckDigit);
        }

        Ok(Self {
            original: value.to_owned(),
            canonical: format!("{value:0>14}"),
        })
    }
}

impl TryFrom<String> for Gtin {
    type Error = GtinError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl Serialize for Gtin {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.original())
    }
}

impl PartialEq for Gtin {
    fn eq(&self, other: &Self) -> bool {
        self.canonical == other.canonical
    }
}

impl Eq for Gtin {}

impl Hash for Gtin {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.canonical.hash(state);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum GtinError {
    #[error("a GTIN must contain 8, 12, 13, or 14 digits")]
    InvalidLength,
    #[error("a GTIN must contain only ASCII digits")]
    NonDigit,
    #[error("the GTIN check digit is invalid")]
    InvalidCheckDigit,
}

impl GtinError {
    /// Stable error code independent of the display message.
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidLength => "invalid_gtin_length",
            Self::NonDigit => "invalid_gtin_digit",
            Self::InvalidCheckDigit => "invalid_gtin_check_digit",
        }
    }
}
