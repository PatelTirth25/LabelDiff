use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    DomainError, NonNegativeDecimal, NutrientBasis, PackQuantity,
    normalization::collapse_whitespace,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NutrientUnit {
    G,
    Mg,
    Kcal,
    Kj,
}

impl NutrientUnit {
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::G => "g",
            Self::Mg => "mg",
            Self::Kcal => "kcal",
            Self::Kj => "kj",
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::G | Self::Mg => "g",
            Self::Kcal => "kcal",
            Self::Kj => "kj",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NutrientClaim {
    pub code: String,
    pub value: NonNegativeDecimal,
    pub unit: NutrientUnit,
    pub basis: NutrientBasis,
}

impl NutrientClaim {
    pub fn field_key(&self) -> String {
        format!(
            "nutrient:{}:{}:{}:{}",
            self.code.trim().to_ascii_lowercase(),
            self.unit.key(),
            self.basis.preparation.code(),
            self.basis.reference.code()
        )
    }

    fn canonicalize(&mut self) -> Result<(), DomainError> {
        self.code = self.code.trim().to_ascii_lowercase();
        if self.code.is_empty()
            || self.code.len() > 64
            || !self
                .code
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(DomainError::InvalidNutrientCode);
        }
        if self.unit == NutrientUnit::Mg {
            let amount = self.value.as_decimal();
            self.value = NonNegativeDecimal::from_exact_parts(
                amount.mantissa().unsigned_abs(),
                amount.scale() + 3,
            )?;
            self.unit = NutrientUnit::G;
        }
        Ok(())
    }
}

/// Empty fields represent missing claims. An explicit empty ingredient list is a claim.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelClaims {
    pub net_quantity: Option<PackQuantity>,
    pub ingredients: Option<Vec<String>>,
    pub nutrients: Vec<NutrientClaim>,
}

impl LabelClaims {
    pub fn canonicalize(mut self) -> Result<Self, DomainError> {
        if let Some(pack) = &mut self.net_quantity {
            pack.each = pack.each.convert_to(pack.each.unit.base_unit())?;
        }
        if let Some(ingredients) = &mut self.ingredients {
            for ingredient in ingredients {
                *ingredient = collapse_whitespace(ingredient);
                if ingredient.is_empty() {
                    return Err(DomainError::InvalidIngredient);
                }
            }
        }
        let mut nutrients = BTreeMap::new();
        for mut nutrient in self.nutrients {
            nutrient.canonicalize()?;
            if nutrients.insert(nutrient.field_key(), nutrient).is_some() {
                return Err(DomainError::DuplicateNutrient);
            }
        }
        self.nutrients = nutrients.into_values().collect();
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelSnapshot {
    schema_version: u16,
    claims: LabelClaims,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelField {
    NetQuantity,
    Ingredients,
    Nutrients,
}

impl LabelSnapshot {
    pub const SCHEMA_VERSION: u16 = 1;

    pub fn claims(&self) -> &LabelClaims {
        &self.claims
    }

    pub fn from_claims(claims: LabelClaims) -> Result<Self, DomainError> {
        Ok(Self {
            schema_version: Self::SCHEMA_VERSION,
            claims: claims.canonicalize()?,
        })
    }

    pub fn with_claims(&self, claims: LabelClaims) -> Result<Self, DomainError> {
        let claims = claims.canonicalize()?;
        let mut nutrients = BTreeMap::new();
        for claim in self
            .claims
            .nutrients
            .iter()
            .cloned()
            .chain(claims.nutrients)
        {
            nutrients.insert(claim.field_key(), claim);
        }
        Ok(Self {
            schema_version: Self::SCHEMA_VERSION,
            claims: LabelClaims {
                net_quantity: claims.net_quantity.or(self.claims.net_quantity),
                ingredients: claims
                    .ingredients
                    .or_else(|| self.claims.ingredients.clone()),
                nutrients: nutrients.into_values().collect(),
            },
        })
    }

    pub fn is_empty(&self) -> bool {
        self.claims == LabelClaims::default()
    }

    pub fn fingerprint(&self) -> [u8; 32] {
        let mut canonical = serde_json::to_value(self).expect("canonical label serialization");
        canonical.sort_all_objects();
        Sha256::digest(canonical.to_string()).into()
    }

    pub fn material_diff(&self, other: &Self) -> Vec<LabelField> {
        [
            (
                self.claims.net_quantity != other.claims.net_quantity,
                LabelField::NetQuantity,
            ),
            (
                self.claims.ingredients != other.claims.ingredients,
                LabelField::Ingredients,
            ),
            (
                self.claims.nutrients != other.claims.nutrients,
                LabelField::Nutrients,
            ),
        ]
        .into_iter()
        .filter_map(|(changed, field)| changed.then_some(field))
        .collect()
    }
}
