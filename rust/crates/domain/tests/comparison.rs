use labeldiff_domain::{
    ComparisonUnknown, Currency, LabelClaims, LabelSnapshot, Money, NutrientBasis, NutrientClaim,
    NutrientReference, NutrientUnit, Preparation, comparison_values, nutrients_for_comparison,
};

fn label(
    quantity: &str,
    protein: &str,
    reference: NutrientReference,
    preparation: Preparation,
) -> LabelSnapshot {
    LabelSnapshot::from_claims(LabelClaims {
        net_quantity: Some(quantity.parse().unwrap()),
        nutrients: vec![NutrientClaim {
            code: "protein".into(),
            value: protein.parse().unwrap(),
            unit: NutrientUnit::G,
            basis: NutrientBasis {
                preparation,
                reference,
            },
        }],
        ..LabelClaims::default()
    })
    .unwrap()
}

#[test]
fn calculates_protein_and_price_for_350g_and_1kg() {
    for (quantity, price, expected_protein, expected_cost) in [
        ("350 g", 17500, "98", "1.79"),
        ("1 kg", 50000, "280", "1.79"),
        ("2 x 175 g", 17500, "98", "1.79"),
        ("100 g", 1, "2", "0.01"),
    ] {
        let protein = if quantity == "100 g" { "2" } else { "28" };
        let snapshot = label(
            quantity,
            protein,
            NutrientReference::Per100Grams,
            Preparation::AsSold,
        );
        let values = comparison_values(
            &snapshot,
            Some(Money {
                currency: Currency::Inr,
                minor_units: price,
            }),
        );
        assert_eq!(
            String::from(values.protein_g_per_pack.unwrap()),
            expected_protein
        );
        assert_eq!(
            String::from(values.cost_inr_per_protein_g.unwrap()),
            expected_cost
        );
    }
}

#[test]
fn distinguishes_zero_missing_price_and_incompatible_bases() {
    let as_sold = Preparation::AsSold;
    let per_100g = NutrientReference::Per100Grams;
    let zero = comparison_values(
        &label("350 g", "0", per_100g, as_sold),
        Some(Money {
            currency: Currency::Inr,
            minor_units: 17500,
        }),
    );
    assert_eq!(String::from(zero.protein_g_per_pack.unwrap()), "0");
    assert_eq!(
        zero.cost_inr_per_protein_g,
        Err(ComparisonUnknown::ZeroProtein)
    );
    let no_price = comparison_values(&label("350 g", "28", per_100g, as_sold), None);
    assert_eq!(
        no_price.cost_inr_per_protein_g,
        Err(ComparisonUnknown::MissingPrice)
    );
    for (qty, basis, preparation) in [
        ("350 ml", per_100g, as_sold),
        ("350 g", NutrientReference::PerServing, as_sold),
        ("350 g", per_100g, Preparation::AsPrepared),
    ] {
        assert_eq!(
            comparison_values(&label(qty, "28", basis, preparation), None).protein_g_per_pack,
            Err(ComparisonUnknown::IncompatibleBasis)
        );
    }
    let drinks = comparison_values(
        &label("1 l", "2.5", NutrientReference::Per100Milliliters, as_sold),
        None,
    );
    assert_eq!(String::from(drinks.protein_g_per_pack.unwrap()), "25");
}

#[test]
fn energy_units_normalize_without_combining_bases() {
    let energy = |value: &str, unit, reference| NutrientClaim {
        code: "energy".into(),
        value: value.parse().unwrap(),
        unit,
        basis: NutrientBasis {
            preparation: Preparation::AsSold,
            reference,
        },
    };
    let old = energy("100", NutrientUnit::Kcal, NutrientReference::Per100Grams);
    let native = energy("418", NutrientUnit::Kj, NutrientReference::Per100Grams);
    let serving = energy("100", NutrientUnit::Kcal, NutrientReference::PerServing);
    let snapshot = LabelSnapshot::from_claims(LabelClaims {
        nutrients: vec![old, native.clone(), serving],
        ..LabelClaims::default()
    })
    .unwrap();
    let nutrients = nutrients_for_comparison(&snapshot);
    assert_eq!(nutrients.len(), 2);
    assert_eq!(nutrients[&native.field_key()], native);
    let per_serving = &nutrients["nutrient:energy:kj:as_sold:per_serving"];
    assert_eq!(String::from(per_serving.value), "418.4");
}
