use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum Market {
    #[serde(rename = "IN")]
    India,
}

impl Market {
    pub const fn code(self) -> &'static str {
        match self {
            Self::India => "IN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ProductCategory {
    PeanutButter,
    ProteinBars,
}

impl ProductCategory {
    pub const fn code(self) -> &'static str {
        match self {
            Self::PeanutButter => "peanut_butter",
            Self::ProteinBars => "protein_bars",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum Currency {
    #[serde(rename = "INR")]
    Inr,
}

impl Currency {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Inr => "INR",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Money {
    pub currency: Currency,
    /// Whole minor units, which are paise for INR.
    pub minor_units: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preparation {
    AsSold,
    AsPrepared,
}

impl Preparation {
    pub const fn code(self) -> &'static str {
        match self {
            Self::AsSold => "as_sold",
            Self::AsPrepared => "as_prepared",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NutrientReference {
    #[serde(rename = "per_100g")]
    Per100Grams,
    #[serde(rename = "per_100ml")]
    Per100Milliliters,
    #[serde(rename = "per_serving")]
    PerServing,
}

impl NutrientReference {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Per100Grams => "per_100g",
            Self::Per100Milliliters => "per_100ml",
            Self::PerServing => "per_serving",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NutrientBasis {
    pub preparation: Preparation,
    pub reference: NutrientReference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Unverified,
    /// Reviewed evidence supports the label declaration.
    Verified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "precision", content = "value", rename_all = "snake_case")]
pub enum SourceTimestamp {
    Date(NaiveDate),
    Instant(DateTime<Utc>),
}
