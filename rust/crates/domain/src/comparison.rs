use std::collections::BTreeMap;

use crate::{
    Currency, LabelSnapshot, Money, NonNegativeDecimal, NutrientClaim, NutrientReference,
    NutrientUnit, Preparation, Quantity, QuantityUnit,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonUnknown {
    MissingQuantity,
    MissingProtein,
    IncompatibleBasis,
    MissingPrice,
    ZeroProtein,
    OutsideDecimalRange,
}

impl ComparisonUnknown {
    pub const fn code(self) -> &'static str {
        match self {
            Self::MissingQuantity => "missing_quantity",
            Self::MissingProtein => "missing_protein",
            Self::IncompatibleBasis => "incompatible_basis",
            Self::MissingPrice => "missing_price",
            Self::ZeroProtein => "zero_protein",
            Self::OutsideDecimalRange => "outside_decimal_range",
        }
    }
}

pub struct ComparisonValues {
    pub net_quantity: Option<Quantity>,
    pub protein_g_per_pack: Result<NonNegativeDecimal, ComparisonUnknown>,
    pub cost_inr_per_protein_g: Result<NonNegativeDecimal, ComparisonUnknown>,
}

pub fn comparison_values(snapshot: &LabelSnapshot, price: Option<Money>) -> ComparisonValues {
    let pack = snapshot.claims().net_quantity.map(|pack| {
        pack.total()
            .and_then(|total| total.convert_to(total.unit.base_unit()))
            .map_err(|_| ComparisonUnknown::OutsideDecimalRange)
    });
    let protein_g_per_pack = pack
        .ok_or(ComparisonUnknown::MissingQuantity)
        .and_then(|total| total)
        .and_then(|quantity| protein_per_pack(snapshot, quantity));
    let cost_inr_per_protein_g = price
        .ok_or(ComparisonUnknown::MissingPrice)
        .and_then(|price| {
            protein_g_per_pack.and_then(|protein| cost_per_protein_gram(price, protein))
        });
    ComparisonValues {
        net_quantity: pack.and_then(Result::ok),
        protein_g_per_pack,
        cost_inr_per_protein_g,
    }
}

fn protein_per_pack(
    snapshot: &LabelSnapshot,
    quantity: Quantity,
) -> Result<NonNegativeDecimal, ComparisonUnknown> {
    let reference = if quantity.unit == QuantityUnit::Gram {
        NutrientReference::Per100Grams
    } else {
        NutrientReference::Per100Milliliters
    };
    let proteins = snapshot
        .claims()
        .nutrients
        .iter()
        .filter(|claim| claim.code == "protein");
    let protein = proteins
        .clone()
        .find(|claim| {
            claim.unit == NutrientUnit::G
                && claim.basis.preparation == Preparation::AsSold
                && claim.basis.reference == reference
        })
        .ok_or_else(|| {
            if proteins.count() == 0 {
                ComparisonUnknown::MissingProtein
            } else {
                ComparisonUnknown::IncompatibleBasis
            }
        })?;
    exact_product(protein.value, quantity.amount, 2).ok_or(ComparisonUnknown::OutsideDecimalRange)
}

fn exact_product(
    left: NonNegativeDecimal,
    right: NonNegativeDecimal,
    extra_scale: u32,
) -> Option<NonNegativeDecimal> {
    let left = left.as_decimal();
    let right = right.as_decimal();
    let mantissa = left
        .mantissa()
        .unsigned_abs()
        .checked_mul(right.mantissa().unsigned_abs())?;
    NonNegativeDecimal::from_exact_parts(mantissa, left.scale() + right.scale() + extra_scale).ok()
}

fn cost_per_protein_gram(
    price: Money,
    protein: NonNegativeDecimal,
) -> Result<NonNegativeDecimal, ComparisonUnknown> {
    let grams = protein.as_decimal();
    let denominator = grams.mantissa().unsigned_abs();
    if denominator == 0 {
        return Err(ComparisonUnknown::ZeroProtein);
    }
    match price.currency {
        Currency::Inr => {
            // Work in paise until the final step. The remainder implements half-up rounding.
            let numerator = u128::from(price.minor_units)
                .checked_mul(10u128.pow(grams.scale()))
                .ok_or(ComparisonUnknown::OutsideDecimalRange)?;
            let paise = numerator / denominator
                + u128::from(numerator % denominator >= denominator.div_ceil(2));
            NonNegativeDecimal::from_exact_parts(paise, 2)
                .map_err(|_| ComparisonUnknown::OutsideDecimalRange)
        }
    }
}

/// Match nutrient rows only when both basis and unit agree. Native kJ takes precedence when
/// a label prints both energy units, since independently rounded declarations can differ.
pub fn nutrients_for_comparison(snapshot: &LabelSnapshot) -> BTreeMap<String, NutrientClaim> {
    let mut claims = BTreeMap::new();
    for claim in &snapshot.claims().nutrients {
        let mut claim = claim.clone();
        if claim.code == "energy"
            && claim.unit == NutrientUnit::Kcal
            && let Some(value) = exact_product(
                claim.value,
                NonNegativeDecimal::from_exact_parts(4184, 3).expect("exact unit ratio"),
                0,
            )
        {
            claim.value = value;
            claim.unit = NutrientUnit::Kj;
            claims.entry(claim.field_key()).or_insert(claim);
        } else {
            claims.insert(claim.field_key(), claim);
        }
    }
    claims
}
