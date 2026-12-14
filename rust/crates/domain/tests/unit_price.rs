use chrono::{DateTime, TimeDelta, Utc};
use labeldiff_domain::{
    Currency, LabelClaims, LabelSnapshot, Market,
    pricing::{Availability, LocationScope},
    purchase_spec::{
        ClaimEvidence, EvaluationReason as Reason, EvidenceQuality, MatchState, OfferSet,
        PriceContext, PurchaseSpec, SaleOffer, VersionEvidence, evaluate_item_with_prices,
        evaluate_unit_price,
    },
};
use serde_json::json;
use uuid::Uuid;

fn now() -> DateTime<Utc> {
    "2026-12-14T09:00:00Z".parse().unwrap()
}

fn context() -> PriceContext {
    PriceContext {
        currency: Currency::Inr,
        market: Market::India,
        location_scope: LocationScope::National,
        max_age_days: 7,
    }
}

fn offer(id: u128, listing: u128, paise: u32) -> SaleOffer {
    SaleOffer {
        id: Uuid::from_u128(id),
        listing_id: Uuid::from_u128(listing),
        retailer: format!("retailer-{listing}"),
        observed_at: now() - TimeDelta::days(1),
        recorded_at: now(),
        currency: Currency::Inr,
        market: Market::India,
        location: LocationScope::National,
        amount_paise: paise,
        availability: Availability::Available,
        conditional: false,
    }
}

fn prices(offers: &[SaleOffer]) -> OfferSet<'_> {
    OfferSet {
        as_of: now(),
        complete: true,
        offers,
    }
}

#[test]
fn compares_exact_paise_per_kg_even_when_display_rounds_to_budget() {
    for pack in ["350 g", "0.35 kg", "2 x 175 g"] {
        for (price, state, unit_price) in [
            (17500, MatchState::Match, "50000"),
            (17501, MatchState::Mismatch, "50003"),
        ] {
            let result = evaluate_unit_price(
                50000,
                &context(),
                Some(pack.parse().unwrap()),
                prices(&[offer(1, 1, price)]),
            );
            assert_eq!(result.state, state);
            assert_eq!(
                result.evidence.unwrap().unit_price_paise.as_deref(),
                Some(unit_price)
            );
        }
    }
    let result = evaluate_unit_price(
        50000,
        &context(),
        Some("1.000001 kg".parse().unwrap()),
        prices(&[offer(1, 1, 50000)]),
    );
    assert_eq!(result.state, MatchState::Match);
    let result = evaluate_unit_price(
        50000,
        &context(),
        Some("0.999999 kg".parse().unwrap()),
        prices(&[offer(1, 1, 50000)]),
    );
    assert_eq!(result.state, MatchState::Mismatch);
    let displayed = result.evidence.unwrap();
    assert_eq!(displayed.unit_price_paise.as_deref(), Some("50000"));
    assert!(displayed.unit_price_rounded);
    let tiny = "0.0000000000000000000000000001 g".parse().unwrap();
    let result = evaluate_unit_price(
        50000,
        &context(),
        Some(tiny),
        prices(&[offer(1, 1, 100000000)]),
    );
    assert_eq!(result.state, MatchState::Mismatch);
    assert_eq!(result.evidence.unwrap().unit_price_paise, None);
}

#[test]
fn requires_compatible_pack_and_exact_price_scope() {
    let one = offer(1, 1, 17500);
    for (pack, reason) in [
        (None, Reason::MissingNetQuantity),
        (Some("350 ml"), Reason::UnsupportedPackUnit),
        (Some("0 g"), Reason::InvalidNetQuantity),
    ] {
        let result = evaluate_unit_price(
            50000,
            &context(),
            pack.map(|pack| pack.parse().unwrap()),
            prices(std::slice::from_ref(&one)),
        );
        assert_eq!((result.state, result.reason), (MatchState::Unknown, reason));
    }
    let pack = Some("350 g".parse().unwrap());
    let city = PriceContext {
        location_scope: LocationScope::City {
            state: "KA".into(),
            city: "bengaluru".into(),
        },
        ..context()
    };
    assert_eq!(
        evaluate_unit_price(50000, &city, pack, prices(std::slice::from_ref(&one))).reason,
        Reason::MissingSalePrice
    );
    assert_eq!(
        evaluate_unit_price(50000, &context(), pack, prices(&[])).reason,
        Reason::MissingSalePrice
    );
    assert_eq!(
        evaluate_unit_price(
            50000,
            &context(),
            pack,
            OfferSet {
                complete: false,
                ..prices(&[one])
            }
        )
        .reason,
        Reason::OfferLimitExceeded
    );
}

#[test]
fn handles_freshness_and_current_listing_availability() {
    let pack = Some("350 g".parse().unwrap());
    let mut at_limit = offer(1, 1, 17500);
    at_limit.observed_at = now() - TimeDelta::days(7);
    assert_eq!(
        evaluate_unit_price(
            50000,
            &context(),
            pack,
            prices(std::slice::from_ref(&at_limit))
        )
        .state,
        MatchState::Match
    );
    at_limit.observed_at -= TimeDelta::microseconds(1);
    assert_eq!(
        evaluate_unit_price(50000, &context(), pack, prices(&[at_limit])).reason,
        Reason::StaleSalePrice
    );

    let old = offer(1, 1, 10000);
    for (availability, conditional, reason) in [
        (Availability::Unavailable, false, Reason::OfferUnavailable),
        (
            Availability::Unknown,
            false,
            Reason::OfferAvailabilityUnknown,
        ),
        (Availability::Available, true, Reason::ConditionalOffer),
    ] {
        let current = SaleOffer {
            availability,
            conditional,
            observed_at: now(),
            ..offer(2, 1, 11000)
        };
        let result = evaluate_unit_price(50000, &context(), pack, prices(&[old.clone(), current]));
        assert_eq!((result.state, result.reason), (MatchState::Unknown, reason));
        assert_eq!(result.evidence.unwrap().observation_id, Uuid::from_u128(2));
    }
    let future = SaleOffer {
        observed_at: now() + TimeDelta::seconds(1),
        ..offer(3, 1, 1)
    };
    assert_eq!(
        evaluate_unit_price(50000, &context(), pack, prices(&[future])).reason,
        Reason::MissingSalePrice
    );
}

#[test]
fn selects_cheapest_eligible_offer_for_the_exact_reviewed_pack() {
    let spec: PurchaseSpec = serde_json::from_value(json!({
        "schema_version": 1, "category": "peanut_butter", "name": "Budget",
        "requirements": [{"id": "budget", "field": "price.per_kg_paise", "op": "lte", "value": 50000}],
        "price_context": context()
    })).unwrap();
    let snapshot = LabelSnapshot::from_claims(LabelClaims {
        net_quantity: Some("350 g".parse().unwrap()),
        ..LabelClaims::default()
    })
    .unwrap();
    let claim = ClaimEvidence {
        observation_id: Uuid::from_u128(201),
        claim_id: Some(Uuid::from_u128(202)),
        quality: EvidenceQuality::ReviewedLabel,
    };
    let version = VersionEvidence {
        version_id: Uuid::from_u128(2),
        snapshot: &snapshot,
        texture: None,
        protein: None,
        ingredients: None,
        quantity: Some(claim),
    };
    let conditional = SaleOffer {
        conditional: true,
        ..offer(1, 1, 100)
    };
    let offers = [conditional, offer(2, 2, 17501), offer(3, 3, 17500)];
    let weak_quantity = ClaimEvidence {
        quality: EvidenceQuality::ReviewedSourceAssertion,
        ..claim
    };
    let weak = VersionEvidence {
        quantity: Some(weak_quantity),
        ..version
    };
    let result = evaluate_item_with_prices(&spec, &[weak], Some(prices(&offers)));
    assert_eq!(result.versions[0].rules[0].reason, Reason::SourceAssertion);

    let result = evaluate_item_with_prices(&spec, &[version], Some(prices(&offers)));
    let rule = &result.versions[0].rules[0];
    assert_eq!(rule.state, MatchState::Match);
    assert_eq!(rule.evidence, Some(claim));
    assert_eq!(
        rule.price.as_ref().unwrap().observation_id,
        Uuid::from_u128(3)
    );
    assert_eq!(rule.price.as_ref().unwrap().age_seconds, 86400);
}
