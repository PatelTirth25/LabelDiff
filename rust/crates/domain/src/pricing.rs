//! Price capture context and bounded local observation inputs.

use chrono::{DateTime, Datelike, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{Currency, Gtin, Market, PackQuantity, normalize_name};

const MAX_PACK_PRICE_PAISE: u32 = 100_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "scope", rename_all = "snake_case", deny_unknown_fields)]
pub enum LocationScope {
    National,
    City { state: String, city: String },
    PostalCode { code: String },
}

impl LocationScope {
    pub fn normalized(&self) -> Result<Self, PriceError> {
        match self {
            Self::National => Ok(Self::National),
            Self::City { state, city }
                if state.len() == 2
                    && state.bytes().all(|b| b.is_ascii_alphabetic())
                    && !city.chars().any(char::is_control) =>
            {
                let city = normalize_name(city);
                if !(1..=80).contains(&city.len()) {
                    return Err(PriceError::InvalidLocation);
                }
                Ok(Self::City {
                    state: state.to_ascii_uppercase(),
                    city,
                })
            }
            Self::PostalCode { code }
                if code.len() == 6
                    && !code.starts_with('0')
                    && code.bytes().all(|b| b.is_ascii_digit()) =>
            {
                Ok(self.clone())
            }
            _ => Err(PriceError::InvalidLocation),
        }
    }

    pub fn storage_key(&self) -> (&'static str, String) {
        match self {
            Self::National => ("national", String::new()),
            Self::City { state, city } => ("city", format!("{state}:{city}")),
            Self::PostalCode { code } => ("postal_code", code.clone()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceKind {
    Mrp,
    Sale,
}

impl PriceKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Mrp => "mrp",
            Self::Sale => "sale",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Availability {
    Available,
    Unavailable,
    Unknown,
}

impl Availability {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Unavailable => "unavailable",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Promotion {
    MemberOnly,
    Coupon,
    MinimumQuantity { packs: u16 },
    MinimumSpend { paise: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceSourceKind {
    Synthetic,
    AuthorizedReceipt,
    PermittedSource,
}

impl PriceSourceKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Synthetic => "synthetic",
            Self::AuthorizedReceipt => "authorized_receipt",
            Self::PermittedSource => "permitted_source",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceInput {
    pub retailer_key: String,
    pub listing_key: String,
    pub source_kind: PriceSourceKind,
    pub source_key: String,
    pub record_key: String,
    pub gtin: Option<Gtin>,
    /// The retailer's declared pack size, when available.
    pub net_quantity: Option<PackQuantity>,
    pub market: Market,
    pub currency: Currency,
    pub location: LocationScope,
    pub observed_at: DateTime<Utc>,
    pub kind: PriceKind,
    pub amount_paise: u32,
    pub availability: Option<Availability>,
    #[serde(default)]
    pub promotions: Vec<Promotion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceObservation(PriceInput);

impl PriceObservation {
    pub fn input(&self) -> &PriceInput {
        &self.0
    }

    pub fn fingerprint(&self) -> [u8; 32] {
        let input = serde_json::to_vec(&self.0).expect("price input serializes as JSON");
        Sha256::digest(input).into()
    }
}

impl TryFrom<PriceInput> for PriceObservation {
    type Error = PriceError;

    fn try_from(mut input: PriceInput) -> Result<Self, Self::Error> {
        if ![
            &input.retailer_key,
            &input.listing_key,
            &input.source_key,
            &input.record_key,
        ]
        .iter()
        .all(|key| valid_key(key))
        {
            return Err(PriceError::InvalidKey);
        }
        if !(1..=MAX_PACK_PRICE_PAISE).contains(&input.amount_paise) {
            return Err(PriceError::InvalidAmount);
        }
        if !(1..=9999).contains(&input.observed_at.year())
            || !input
                .observed_at
                .timestamp_subsec_nanos()
                .is_multiple_of(1000)
        {
            return Err(PriceError::InvalidObservedAt);
        }
        if (input.kind == PriceKind::Sale) != input.availability.is_some()
            || (input.kind == PriceKind::Mrp && !input.promotions.is_empty())
        {
            return Err(PriceError::InvalidPriceKind);
        }
        if input.promotions.len() > 4
            || input.promotions.iter().any(|promotion| match promotion {
                Promotion::MemberOnly | Promotion::Coupon => false,
                Promotion::MinimumQuantity { packs } => !(2..=100).contains(packs),
                Promotion::MinimumSpend { paise } => !(1..=MAX_PACK_PRICE_PAISE).contains(paise),
            })
        {
            return Err(PriceError::InvalidPromotion);
        }
        if let Some(pack) = &mut input.net_quantity {
            pack.each = pack
                .each
                .convert_to(pack.each.unit.base_unit())
                .map_err(|_| PriceError::InvalidPack)?;
            if pack.each.amount.as_decimal().is_zero() || pack.total().is_err() {
                return Err(PriceError::InvalidPack);
            }
        }
        input.location = input.location.normalized()?;
        Ok(Self(input))
    }
}

fn valid_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PriceError {
    #[error("price keys must have 1 to 128 ASCII letters, digits, dots, dashes or underscores")]
    InvalidKey,
    #[error("price must be between 1 and 100000000 paise")]
    InvalidAmount,
    #[error("sale prices require availability; MRP cannot have availability or promotions")]
    InvalidPriceKind,
    #[error("unsupported promotion conditions or thresholds")]
    InvalidPromotion,
    #[error("invalid India market location scope")]
    InvalidLocation,
    #[error("declared pack quantity must be positive and representable")]
    InvalidPack,
    #[error(
        "observation timestamp must have year 1 through 9999 and at most microsecond precision"
    )]
    InvalidObservedAt,
}
