use labeldiff_domain::{
    LabelClaims, LabelSnapshot, NutrientBasis, NutrientClaim, NutrientReference, NutrientUnit,
    Preparation,
    purchase_spec::{
        ClaimEvidence, EvaluationReason, EvidenceQuality, INGREDIENT_TAXONOMY_VERSION,
        IngredientEvidence, IngredientPresence, IngredientTerm, MatchState, PurchaseSpec,
        RuleValue, VersionEvidence, evaluate_item, evaluate_version, listed_ingredient,
    },
};
use serde_json::{Value, json};
use uuid::Uuid;

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../contracts/fixtures/purchase-spec-v1.json"
    ))
    .unwrap()
}

fn label(
    ingredients: Option<&[&str]>,
    protein: Option<&str>,
    reference: NutrientReference,
) -> LabelSnapshot {
    LabelSnapshot::from_claims(LabelClaims {
        ingredients: ingredients.map(|list| list.iter().map(|term| (*term).into()).collect()),
        nutrients: protein
            .into_iter()
            .map(|value| NutrientClaim {
                code: "protein".into(),
                value: value.parse().unwrap(),
                unit: NutrientUnit::G,
                basis: NutrientBasis {
                    preparation: Preparation::AsSold,
                    reference,
                },
            })
            .collect(),
        ..LabelClaims::default()
    })
    .unwrap()
}

fn evidence(quality: EvidenceQuality, claim: u128) -> ClaimEvidence {
    ClaimEvidence {
        observation_id: Uuid::from_u128(10),
        claim_id: Some(Uuid::from_u128(claim)),
        quality,
    }
}

fn reviewed(snapshot: &LabelSnapshot, id: u128) -> VersionEvidence<'_> {
    let reviewed = EvidenceQuality::ReviewedLabel;
    VersionEvidence {
        version_id: Uuid::from_u128(id),
        snapshot,
        texture: Some(("Extra crunchy", evidence(reviewed, 11))),
        protein: Some(evidence(reviewed, 12)),
        quantity: None,
        ingredients: Some(IngredientEvidence {
            claim: evidence(reviewed, 13),
            complete: true,
        }),
    }
}

fn label_spec() -> PurchaseSpec {
    let mut spec = fixture();
    spec["requirements"].as_array_mut().unwrap().truncate(4);
    spec.as_object_mut().unwrap().remove("price_context");
    serde_json::from_value(spec).unwrap()
}

#[test]
fn validates_whitelisted_rules_and_units_for_both_categories() {
    let spec: PurchaseSpec = serde_json::from_value(fixture()).unwrap();
    assert_eq!(spec.requirements().len(), 5);
    assert_eq!(
        serde_json::to_value(spec).unwrap()["price_context"]["location_scope"]["city"],
        "bengaluru"
    );

    let mut bar = fixture();
    bar["category"] = json!("protein_bars");
    assert!(serde_json::from_value::<PurchaseSpec>(bar.clone()).is_err());
    bar["requirements"].as_array_mut().unwrap().remove(0);
    assert!(serde_json::from_value::<PurchaseSpec>(bar).is_ok());

    let examples = [
        json!({"id":"r","field":"sql","op":"eq","value":"SELECT true"}),
        json!({"id":"r","field":"ingredients.listed_sesame","op":"eq","value":false}),
        json!({"id":"r","field":"ingredients.listed_palm_oil","op":"contains","value":false}),
        json!({"id":"r","field":"ingredients.listed_palm_oil","op":"eq","value":"false"}),
        json!({"id":"r","field":"ingredients.listed_added_sugar","op":"eq","value":null}),
        json!({"id":"r","field":"variant.texture","op":"eq","value":"extra chewy"}),
        json!({"id":"r","field":"nutrition.protein_per_100g_g","op":"gte","value":25}),
        json!({"id":"r","field":"nutrition.protein_per_100g_g","op":"gte","value":"25e0"}),
        json!({"id":"r","field":"nutrition.protein_per_100g_g","op":"gte","value":"-0.1"}),
        json!({"id":"r","field":"nutrition.protein_per_100g_g","op":"gte","value":"100.001"}),
        json!({"id":"r","field":"nutrition.protein_per_100g_g","op":"gte","value":"0.0001"}),
        json!({"id":"r","field":"nutrition.protein_per_100g_g","op":"gte","value":"25","unit":"mg"}),
        json!({"id":"r","field":"price.per_kg_paise","op":"gte","value":50000}),
        json!({"id":"r","field":"price.per_kg_paise","op":"lte","value":50000.1}),
        json!({"id":"r","field":"price.per_kg_paise","op":"lte","value":0}),
        json!({"id":"r","field":"price.per_kg_paise","op":"lte","value":100000001}),
        json!({"id":"","field":"price.per_kg_paise","op":"lte","value":50000}),
    ];
    for rule in examples {
        let mut spec = fixture();
        spec["requirements"] = json!([rule]);
        assert!(
            serde_json::from_value::<PurchaseSpec>(spec).is_err(),
            "{rule}"
        );
    }
}

#[test]
fn rejects_unknown_schema_duplicate_ids_and_unbounded_rules() {
    let original = fixture();
    let mut spec = original.clone();
    spec["schema_version"] = json!(99);
    assert!(serde_json::from_value::<PurchaseSpec>(spec).is_err());
    let mut spec = original.clone();
    spec["requirements"][1]["id"] = spec["requirements"][0]["id"].clone();
    assert!(serde_json::from_value::<PurchaseSpec>(spec).is_err());
    let mut spec = original.clone();
    spec["requirements"] = json!(vec![original["requirements"][0].clone(); 13]);
    assert!(serde_json::from_value::<PurchaseSpec>(spec).is_err());
    let mut spec = original.clone();
    spec["requirements"] = json!([]);
    assert!(serde_json::from_value::<PurchaseSpec>(spec).is_err());
    let mut spec = original.clone();
    spec["price_context"]["max_age_days"] = json!(0);
    assert!(serde_json::from_value::<PurchaseSpec>(spec).is_err());
    let mut spec = original.clone();
    spec["price_context"]["currency"] = json!("USD");
    assert!(serde_json::from_value::<PurchaseSpec>(spec).is_err());
    let mut spec = original;
    spec.as_object_mut().unwrap().remove("price_context");
    assert!(serde_json::from_value::<PurchaseSpec>(spec).is_err());
}

#[test]
fn ingredient_taxonomy_handles_aliases_and_conservative_negatives() {
    let ingredients = |entries: &[&str]| {
        entries
            .iter()
            .map(|term| (*term).into())
            .collect::<Vec<String>>()
    };
    assert_eq!(INGREDIENT_TAXONOMY_VERSION, 1);
    for (term, entries, complete, expected) in [
        (
            IngredientTerm::PalmOil,
            ingredients(&[" Roasted Peanuts ", "REFINED   PALMOLEIN"]),
            true,
            IngredientPresence::Listed,
        ),
        (
            IngredientTerm::PalmOil,
            ingredients(&["Palm sugar"]),
            true,
            IngredientPresence::NotListed,
        ),
        (
            IngredientTerm::PalmOil,
            ingredients(&["Vegetable oil"]),
            true,
            IngredientPresence::Ambiguous,
        ),
        (
            IngredientTerm::PalmOil,
            ingredients(&["Chocolate (vegetable fat)"]),
            true,
            IngredientPresence::Ambiguous,
        ),
        (
            IngredientTerm::AddedSugar,
            ingredients(&["JAGGERY", "Unknown blend"]),
            false,
            IngredientPresence::Listed,
        ),
        (
            IngredientTerm::AddedSugar,
            ingredients(&["Syrup"]),
            true,
            IngredientPresence::Ambiguous,
        ),
        (
            IngredientTerm::AddedSugar,
            ingredients(&["roasted peanuts", "sea salt"]),
            true,
            IngredientPresence::NotListed,
        ),
        (
            IngredientTerm::AddedSugar,
            ingredients(&["roasted peanuts"]),
            false,
            IngredientPresence::Incomplete,
        ),
        (
            IngredientTerm::AddedSugar,
            vec![],
            true,
            IngredientPresence::Incomplete,
        ),
    ] {
        assert_eq!(
            listed_ingredient(term, &entries, complete),
            expected,
            "{term:?} {entries:?}"
        );
    }
}

#[test]
fn tri_state_golden_matrix() {
    use EvaluationReason::*;
    use MatchState::*;
    let spec = label_spec();
    let per_100g = NutrientReference::Per100Grams;
    let cases = [
        (
            Some(&["Roasted peanuts", "Salt"][..]),
            Some("25"),
            per_100g,
            Match,
            [
                RequirementMet,
                RequirementMet,
                RequirementMet,
                RequirementMet,
            ],
        ),
        (
            Some(&["Peanuts", "Syrup"]),
            Some("24.999"),
            per_100g,
            Mismatch,
            [
                RequirementMet,
                BelowMinimum,
                AmbiguousIngredient,
                AmbiguousIngredient,
            ],
        ),
        (
            Some(&["Peanuts"]),
            None,
            per_100g,
            Unknown,
            [
                RequirementMet,
                MissingDeclaration,
                RequirementMet,
                RequirementMet,
            ],
        ),
        (
            Some(&["Peanuts", "Vegetable oil"]),
            Some("25"),
            per_100g,
            Unknown,
            [
                RequirementMet,
                RequirementMet,
                AmbiguousIngredient,
                AmbiguousIngredient,
            ],
        ),
        (
            None,
            Some("25"),
            per_100g,
            Unknown,
            [
                RequirementMet,
                RequirementMet,
                MissingDeclaration,
                MissingDeclaration,
            ],
        ),
        (
            Some(&["Peanuts"]),
            Some("25"),
            NutrientReference::PerServing,
            Unknown,
            [
                RequirementMet,
                IncompatibleNutritionBasis,
                RequirementMet,
                RequirementMet,
            ],
        ),
        (
            Some(&["Peanuts", "Sugar"]),
            Some("0"),
            per_100g,
            Mismatch,
            [RequirementMet, BelowMinimum, ValueDiffers, RequirementMet],
        ),
    ];
    for (ingredients, protein, basis, state, reasons) in cases {
        let snapshot = label(ingredients, protein, basis);
        let result = evaluate_version(&spec, &reviewed(&snapshot, 1));
        assert_eq!(result.state, state, "{ingredients:?}, {protein:?}");
        assert_eq!(
            result
                .rules
                .iter()
                .map(|rule| rule.reason)
                .collect::<Vec<_>>(),
            reasons
        );
    }

    let snapshot = label(Some(&["Peanuts"]), Some("25"), per_100g);
    let mut visible = reviewed(&snapshot, 1);
    visible.protein = Some(evidence(EvidenceQuality::ReviewedSourceAssertion, 99));
    visible.ingredients = Some(IngredientEvidence {
        claim: evidence(EvidenceQuality::Unreviewed, 98),
        complete: true,
    });
    let result = evaluate_version(&spec, &visible);
    assert_eq!(result.rules[1].reason, SourceAssertion);
    assert_eq!(
        result.rules[1].evidence.unwrap().claim_id,
        Some(Uuid::from_u128(99))
    );
    assert_eq!(result.rules[2].reason, UnreviewedEvidence);
    visible.protein = None;
    visible.ingredients = Some(IngredientEvidence {
        claim: evidence(EvidenceQuality::ReviewedLabel, 98),
        complete: false,
    });
    let result = evaluate_version(&spec, &visible);
    assert_eq!(result.rules[1].reason, MissingEvidence);
    assert_eq!(result.rules[2].reason, IncompleteIngredientPanel);
    let full: PurchaseSpec = serde_json::from_value(fixture()).unwrap();
    assert_eq!(
        evaluate_version(&full, &reviewed(&snapshot, 1)).rules[4].reason,
        PriceEvidenceRequired
    );
    assert_eq!(
        evaluate_version(&spec, &reviewed(&snapshot, 1)).rules[2].observed,
        Some(RuleValue::Listed(false))
    );
}

#[test]
fn item_outcomes_require_agreement_across_active_versions() {
    let spec = label_spec();
    let basis = NutrientReference::Per100Grams;
    let matching = label(Some(&["Peanuts"]), Some("28"), basis);
    let low_protein = label(Some(&["Peanuts"]), Some("20"), basis);
    let added_sugar = label(Some(&["Peanuts", "Sugar"]), Some("28"), basis);
    let no_protein = label(Some(&["Peanuts"]), None, basis);
    for (versions, expected_state, expected_reason) in [
        (
            vec![reviewed(&matching, 1), reviewed(&matching, 2)],
            MatchState::Match,
            EvaluationReason::AllVersionsMatch,
        ),
        (
            vec![reviewed(&matching, 1), reviewed(&added_sugar, 2)],
            MatchState::Unknown,
            EvaluationReason::CompetingVersions,
        ),
        (
            vec![reviewed(&matching, 1), reviewed(&no_protein, 2)],
            MatchState::Unknown,
            EvaluationReason::CompetingVersions,
        ),
        (
            vec![reviewed(&low_protein, 2), reviewed(&added_sugar, 3)],
            MatchState::Mismatch,
            EvaluationReason::AllVersionsMismatch,
        ),
        (vec![], MatchState::Unknown, EvaluationReason::NoVersions),
    ] {
        let result = evaluate_item(&spec, &versions);
        assert_eq!(result.state, expected_state);
        assert_eq!(result.reason, expected_reason);
    }
    assert_eq!(
        evaluate_version(&spec, &reviewed(&matching, 1)).state,
        MatchState::Match
    );
}
