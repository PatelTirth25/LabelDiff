use labeldiff_domain::{
    BrandId, Currency, DomainError, Market, Money, NonNegativeDecimal, NutrientBasis,
    NutrientReference, Preparation, ProductFamilyId, Quantity, QuantityUnit, SourceTimestamp,
    TradeItemId, VariantId, VerificationStatus,
};
use rust_decimal::Decimal;
use serde_json::{from_value, json, to_value};
use uuid::Uuid;

#[test]
fn product_ids_are_uuid_backed() {
    let raw = "12345678-1234-4234-8234-123456789abc";
    let uuid = Uuid::parse_str(raw).unwrap();
    let trade_item: TradeItemId = raw.parse().unwrap();

    assert_eq!(trade_item.as_uuid(), uuid);
    assert_eq!(TradeItemId::from(uuid), trade_item);
    assert_eq!(BrandId::from(uuid).as_uuid(), uuid);
    assert_eq!(ProductFamilyId::from(uuid).as_uuid(), uuid);
    assert_eq!(VariantId::from(uuid).as_uuid(), uuid);
    assert_eq!(to_value(trade_item).unwrap(), json!(raw));
    assert_eq!(from_value::<TradeItemId>(json!(raw)).unwrap(), trade_item);
    assert_eq!(
        "invalid".parse::<TradeItemId>(),
        Err(DomainError::InvalidId)
    );
}

#[test]
fn quantities_round_trip_as_exact_decimal_strings() {
    let quantity = from_value::<Quantity>(json!({"amount": "0.3500", "unit": "kg"})).unwrap();

    assert_eq!(quantity.amount.as_decimal(), Decimal::new(35, 2));
    assert_eq!(quantity.unit, QuantityUnit::Kilogram);
    assert_eq!(
        to_value(quantity).unwrap(),
        json!({"amount": "0.35", "unit": "kg"})
    );
    assert!(from_value::<Quantity>(json!({"amount": 0.35, "unit": "kg"})).is_err());
}

#[test]
fn malformed_negative_and_inexact_amounts_are_rejected() {
    for raw in [
        "", ".", ".5", "1.", "1..2", "1,2", "1_000", "1e-2", "1 g", " 1", "１２",
    ] {
        assert_eq!(
            raw.parse::<NonNegativeDecimal>(),
            Err(DomainError::InvalidDecimal),
            "{raw}"
        );
    }
    let inexact = "0.00000000000000000000000000001";
    assert_eq!(
        inexact.parse::<NonNegativeDecimal>(),
        Err(DomainError::InvalidDecimal)
    );
    assert_eq!(
        "-0.01".parse::<NonNegativeDecimal>(),
        Err(DomainError::NegativeAmount)
    );
    assert_eq!(
        NonNegativeDecimal::try_from(Decimal::NEGATIVE_ONE),
        Err(DomainError::NegativeAmount)
    );
    assert!(from_value::<Quantity>(json!({"amount": "-1", "unit": "g"})).is_err());
    assert_eq!(DomainError::InvalidDecimal.code(), "invalid_decimal");
    assert_eq!(DomainError::NegativeAmount.code(), "negative_amount");
}

#[test]
fn an_unknown_quantity_differs_from_zero() {
    let unknown = from_value::<Option<Quantity>>(json!(null)).unwrap();
    let zero = from_value::<Option<Quantity>>(json!({"amount": "0", "unit": "g"})).unwrap();

    assert_eq!(unknown, None);
    assert_eq!(zero.unwrap().amount.as_decimal(), Decimal::ZERO);
    assert_ne!(unknown, zero);
}

#[test]
fn milliliters_are_incompatible_with_grams_without_density() {
    let volume = from_value::<Quantity>(json!({"amount": "100", "unit": "ml"})).unwrap();

    assert_eq!(
        volume.unit.require_compatible(QuantityUnit::Gram),
        Err(DomainError::IncompatibleUnits)
    );
    assert_eq!(
        QuantityUnit::Gram.require_compatible(volume.unit),
        Err(DomainError::IncompatibleUnits)
    );
    assert_eq!(volume.unit.require_compatible(QuantityUnit::Liter), Ok(()));
    assert_eq!(
        QuantityUnit::Kilogram.require_compatible(QuantityUnit::Gram),
        Ok(())
    );
}

#[test]
fn market_currency_and_basis_are_explicit() {
    assert_eq!(from_value::<Market>(json!("IN")).unwrap(), Market::India);
    assert!(from_value::<Market>(json!("US")).is_err());
    let price = from_value::<Money>(json!({"currency": "INR", "minor_units": 17500})).unwrap();
    assert_eq!(
        price,
        Money {
            currency: Currency::Inr,
            minor_units: 17_500
        }
    );
    assert!(from_value::<Money>(json!({"currency": "INR", "minor_units": 1.75})).is_err());

    let basis_json = json!({"preparation": "as_prepared", "reference": "per_100ml"});
    let basis: NutrientBasis = from_value(basis_json.clone()).unwrap();
    assert_eq!(basis.preparation, Preparation::AsPrepared);
    assert_eq!(basis.reference, NutrientReference::Per100Milliliters);
    assert_eq!(to_value(basis).unwrap(), basis_json);
    assert_eq!(
        to_value(VerificationStatus::Verified).unwrap(),
        json!("verified")
    );
}

#[test]
fn source_timestamps_preserve_precision() {
    let date_json = json!({"precision": "date", "value": "2026-12-13"});
    let date: SourceTimestamp = from_value(date_json.clone()).unwrap();
    assert!(matches!(date, SourceTimestamp::Date(_)));
    assert_eq!(to_value(date).unwrap(), date_json);

    let instant = from_value::<SourceTimestamp>(json!({
        "precision": "instant", "value": "2026-12-13T05:30:00+05:30"
    }))
    .unwrap();
    assert!(matches!(instant, SourceTimestamp::Instant(_)));
    assert_eq!(
        to_value(instant).unwrap(),
        json!({"precision": "instant", "value": "2026-12-13T00:00:00Z"})
    );
    assert!(
        from_value::<SourceTimestamp>(json!({"precision": "instant", "value": "2026-12-13"}))
            .is_err()
    );
}
