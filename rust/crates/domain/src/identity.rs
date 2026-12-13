use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{DomainError, Market, PackQuantity, normalize_name};

macro_rules! product_ids {
    ($($name:ident),+ $(,)?) => {
        $(
            #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
            #[serde(transparent)]
            pub struct $name(Uuid);

            impl $name {
                pub const fn as_uuid(self) -> Uuid {
                    self.0
                }
            }

            impl From<Uuid> for $name {
                fn from(value: Uuid) -> Self {
                    Self(value)
                }
            }

            impl FromStr for $name {
                type Err = DomainError;

                fn from_str(value: &str) -> Result<Self, Self::Err> {
                    Uuid::parse_str(value).map(Self).map_err(|_| DomainError::InvalidId)
                }
            }
        )+
    };
}

product_ids!(
    BrandId,
    ProductFamilyId,
    VariantId,
    TradeItemId,
    IdentityConflictId
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeItemIdentity {
    pub brand: String,
    pub family: String,
    pub variant: String,
    pub market: Market,
    pub pack: PackQuantity,
}

impl TradeItemIdentity {
    /// Canonical identity attributes used to verify a match after looking up a GTIN.
    pub fn canonicalize(&self) -> Result<Self, DomainError> {
        let each = self.pack.each;
        Ok(Self {
            brand: identity_name_key(&self.brand)?,
            family: identity_name_key(&self.family)?,
            variant: identity_name_key(&self.variant)?,
            market: self.market,
            pack: PackQuantity {
                count: self.pack.count,
                each: each.convert_to(each.unit.base_unit())?,
            },
        })
    }
}

fn identity_name_key(value: &str) -> Result<String, DomainError> {
    let key = normalize_name(value);
    if key.is_empty() || key.len() > 512 || key.contains('\0') {
        return Err(DomainError::InvalidIdentityName);
    }
    Ok(key)
}
