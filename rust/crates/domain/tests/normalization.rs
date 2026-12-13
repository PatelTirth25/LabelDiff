use labeldiff_domain::{DomainError, PackQuantity, Quantity, QuantityUnit, normalize_name};

#[test]
fn names_keep_punctuation_accents_and_word_order() {
    assert_eq!(
        normalize_name("  CAFÉ\u{00a0}  Peanut-Butter\n"),
        "café peanut-butter"
    );
    assert_ne!(
        normalize_name("Peanut-Butter"),
        normalize_name("Peanut Butter")
    );
    assert_ne!(
        normalize_name("Café Crunchy"),
        normalize_name("Crunchy Cafe")
    );
}

#[test]
fn compatible_pack_units_convert_exactly_in_both_directions() {
    for (small, large, small_unit, large_unit) in [
        (
            "350 g",
            "0.35 kg",
            QuantityUnit::Gram,
            QuantityUnit::Kilogram,
        ),
        (
            "125mL",
            "0.125 L",
            QuantityUnit::Milliliter,
            QuantityUnit::Liter,
        ),
        (
            "0.001 g",
            "0.000001 kg",
            QuantityUnit::Gram,
            QuantityUnit::Kilogram,
        ),
    ] {
        let small: Quantity = small.parse().unwrap();
        let large: Quantity = large.parse().unwrap();
        assert_eq!(large.convert_to(small_unit), Ok(small));
        assert_eq!(small.convert_to(large_unit), Ok(large));
    }
}

#[test]
fn multipacks_preserve_count_and_per_pack_size() {
    let one: PackQuantity = "350 g".parse().unwrap();
    for raw in ["2 × 175 g", "2x175g", "2 X 175g"] {
        let pack: PackQuantity = raw.parse().unwrap();
        assert_eq!(pack.count.get(), 2);
        assert_eq!(pack.each, "175 g".parse().unwrap());
        assert_eq!(pack.total(), Ok(one.each));
        assert_ne!(pack, one);
    }
}

#[test]
fn rejects_missing_units_and_ambiguous_packaging() {
    for (raw, error) in [
        (" ", DomainError::MissingQuantity),
        ("2 × ", DomainError::MissingQuantity),
        ("350", DomainError::MissingUnit),
        ("2 × 175", DomainError::MissingUnit),
        ("350 oz", DomainError::UnsupportedUnit),
        ("350–400 g", DomainError::UnsupportedUnit),
        ("350 g + 50 g", DomainError::UnsupportedUnit),
        ("350 g (2 packs)", DomainError::UnsupportedUnit),
        ("2 packs of 175 g", DomainError::UnsupportedUnit),
        ("0 × 175 g", DomainError::InvalidPackCount),
        ("2.5 × 175 g", DomainError::InvalidPackCount),
        ("-175 g", DomainError::NegativeAmount),
    ] {
        assert_eq!(raw.parse::<PackQuantity>(), Err(error), "{raw:?}");
    }
}

#[test]
fn exact_calculations_reject_rounding_and_incompatible_units() {
    let tiny: Quantity = "0.0000000000000000000000000001 g".parse().unwrap();
    assert_eq!(
        tiny.convert_to(QuantityUnit::Kilogram),
        Err(DomainError::InexactQuantity)
    );
    assert_eq!(
        tiny.convert_to(QuantityUnit::Milliliter),
        Err(DomainError::IncompatibleUnits)
    );
    let large: PackQuantity = "2 × 7922816251426433759354395033.4 kg".parse().unwrap();
    assert_eq!(large.total(), Err(DomainError::InexactQuantity));
    assert_eq!(
        large.each.convert_to(QuantityUnit::Gram),
        Err(DomainError::InexactQuantity)
    );
}
