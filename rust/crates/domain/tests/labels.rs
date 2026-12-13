use labeldiff_domain::{
    LabelClaims, LabelField, LabelSnapshot, NutrientBasis, NutrientClaim, NutrientReference,
    NutrientUnit, Preparation,
};

fn label(quantity: &str, ingredients: &[&str], nutrients: Vec<NutrientClaim>) -> LabelSnapshot {
    LabelSnapshot::from_claims(LabelClaims {
        net_quantity: Some(quantity.parse().unwrap()),
        ingredients: Some(ingredients.iter().map(|text| text.to_string()).collect()),
        nutrients,
    })
    .unwrap()
}

fn nutrient(code: &str, value: &str, unit: NutrientUnit) -> NutrientClaim {
    NutrientClaim {
        code: code.into(),
        value: value.parse().unwrap(),
        unit,
        basis: NutrientBasis {
            preparation: Preparation::AsSold,
            reference: NutrientReference::Per100Grams,
        },
    }
}

#[test]
fn fingerprint_ignores_whitespace_decimal_and_compatible_unit_formatting() {
    let first = label(
        "350 g",
        &["Roasted peanuts", "Salt"],
        vec![
            nutrient("protein", "28", NutrientUnit::G),
            nutrient("sodium", "175", NutrientUnit::Mg),
        ],
    );
    let equivalent = label(
        "0.350 kg",
        &[" Roasted\u{00a0} peanuts  ", "\nSalt"],
        vec![
            nutrient("SODIUM", "0.17500", NutrientUnit::G),
            nutrient("protein", "28.000", NutrientUnit::G),
        ],
    );
    assert_eq!(first.fingerprint(), equivalent.fingerprint());
    assert!(first.material_diff(&equivalent).is_empty());
}

#[test]
fn ingredient_order_and_pack_count_are_material() {
    let first = label("350 g", &["Peanuts", "Salt"], vec![]);
    let changed = label("2 × 175 g", &["Salt", "Peanuts"], vec![]);
    assert_ne!(first.fingerprint(), changed.fingerprint());
    assert_eq!(
        first.material_diff(&changed),
        [LabelField::NetQuantity, LabelField::Ingredients]
    );
}

#[test]
fn missing_fields_and_individual_nutrients_are_preserved() {
    let first = label(
        "350 g",
        &["Peanuts"],
        vec![
            nutrient("protein", "25", NutrientUnit::G),
            nutrient("sodium", "50", NutrientUnit::Mg),
        ],
    );
    let missing = first.with_claims(LabelClaims::default()).unwrap();
    assert_eq!(first, missing);
    let patched = first
        .with_claims(LabelClaims {
            nutrients: vec![nutrient("protein", "0", NutrientUnit::G)],
            ..LabelClaims::default()
        })
        .unwrap();
    let expected = label(
        "350 g",
        &["Peanuts"],
        vec![
            nutrient("protein", "0", NutrientUnit::G),
            nutrient("sodium", "50", NutrientUnit::Mg),
        ],
    );
    assert_eq!(patched, expected);
    assert_eq!(first.material_diff(&patched), [LabelField::Nutrients]);
}
