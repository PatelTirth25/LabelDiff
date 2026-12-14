use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;
use uuid::Uuid;

use super::{EvaluationReason as Reason, MatchState, PriceContext};
use crate::{
    Currency, Market, PackQuantity, QuantityUnit,
    pricing::{Availability, LocationScope},
};

#[derive(Debug, Clone)]
pub struct SaleOffer {
    pub id: Uuid,
    pub listing_id: Uuid,
    pub retailer: String,
    pub observed_at: DateTime<Utc>,
    pub recorded_at: DateTime<Utc>,
    pub market: Market,
    pub currency: Currency,
    pub location: LocationScope,
    pub amount_paise: u32,
    pub availability: Availability,
    pub conditional: bool,
}

#[derive(Clone, Copy)]
pub struct OfferSet<'a> {
    pub as_of: DateTime<Utc>,
    pub complete: bool,
    pub offers: &'a [SaleOffer],
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PriceEvidence {
    pub observation_id: Uuid,
    pub retailer: String,
    pub location: LocationScope,
    pub observed_at: DateTime<Utc>,
    pub age_seconds: i64,
    pub pack_price_paise: u32,
    /// Rounded whole paise for display. Comparisons use the exact ratio.
    pub unit_price_paise: Option<String>,
    pub unit_price_rounded: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct UnitPriceAssessment {
    pub state: MatchState,
    pub reason: Reason,
    pub evidence: Option<PriceEvidence>,
}

impl UnitPriceAssessment {
    fn unknown(reason: Reason, evidence: Option<PriceEvidence>) -> Self {
        Self {
            state: MatchState::Unknown,
            reason,
            evidence,
        }
    }
}

impl SaleOffer {
    fn recency(&self) -> (DateTime<Utc>, DateTime<Utc>, Uuid) {
        (self.observed_at, self.recorded_at, self.id)
    }

    fn evidence(&self, age: TimeDelta, unit_price: Option<(String, bool)>) -> PriceEvidence {
        let (unit_price_paise, unit_price_rounded) = match unit_price {
            Some((value, rounded)) => (Some(value), rounded),
            None => (None, false),
        };
        PriceEvidence {
            observation_id: self.id,
            retailer: self.retailer.clone(),
            location: self.location.clone(),
            observed_at: self.observed_at,
            age_seconds: age.num_seconds(),
            pack_price_paise: self.amount_paise,
            unit_price_paise,
            unit_price_rounded,
        }
    }
}

pub fn evaluate_unit_price(
    budget_paise_per_kg: u32,
    context: &PriceContext,
    pack: Option<PackQuantity>,
    prices: OfferSet<'_>,
) -> UnitPriceAssessment {
    let Some(pack) = pack else {
        return UnitPriceAssessment::unknown(Reason::MissingNetQuantity, None);
    };
    if pack.each.unit.base_unit() != QuantityUnit::Gram {
        return UnitPriceAssessment::unknown(Reason::UnsupportedPackUnit, None);
    }
    let Ok(total) = pack
        .total()
        .and_then(|total| total.convert_to(QuantityUnit::Gram))
    else {
        return UnitPriceAssessment::unknown(Reason::InvalidNetQuantity, None);
    };
    let grams = total.amount.as_decimal();
    let mantissa = grams.mantissa().unsigned_abs();
    if mantissa == 0 {
        return UnitPriceAssessment::unknown(Reason::InvalidNetQuantity, None);
    }
    if !prices.complete {
        return UnitPriceAssessment::unknown(Reason::OfferLimitExceeded, None);
    }

    let mut latest: HashMap<Uuid, &SaleOffer> = HashMap::new();
    for offer in prices.offers {
        if offer.location != context.location_scope
            || offer.market != context.market
            || offer.currency != context.currency
            || offer.observed_at > prices.as_of
        {
            continue;
        }
        latest
            .entry(offer.listing_id)
            .and_modify(|existing| {
                if offer.recency() > existing.recency() {
                    *existing = offer;
                }
            })
            .or_insert(offer);
    }

    let max_age = TimeDelta::days(i64::from(context.max_age_days));
    let eligible = latest
        .values()
        .copied()
        .filter(|offer| exclusion(offer, prices.as_of - offer.observed_at, max_age).is_none())
        .min_by(|left, right| {
            left.amount_paise
                .cmp(&right.amount_paise)
                .then_with(|| right.recency().cmp(&left.recency()))
        });
    let Some(offer) = eligible else {
        return match latest.values().max_by_key(|offer| offer.recency()) {
            None => UnitPriceAssessment::unknown(Reason::MissingSalePrice, None),
            Some(offer) => {
                let age = prices.as_of - offer.observed_at;
                let reason =
                    exclusion(offer, age, max_age).expect("the listing has no eligible price");
                UnitPriceAssessment::unknown(reason, Some(offer.evidence(age, None)))
            }
        };
    };
    let scaled_price =
        (u128::from(offer.amount_paise) * 1000).checked_mul(10u128.pow(grams.scale()));
    // A decimal mantissa and u32 budget always fit on the right. Overflow on the left
    // therefore means the exact price is greater than the budget.
    let within_budget = scaled_price
        .is_some_and(|numerator| numerator <= u128::from(budget_paise_per_kg) * mantissa);
    let rounded = scaled_price.map(|numerator| {
        let remainder = numerator % mantissa;
        let rounded_paise = numerator / mantissa + u128::from(remainder >= mantissa.div_ceil(2));
        (rounded_paise.to_string(), remainder != 0)
    });
    let (state, reason) = if within_budget {
        (MatchState::Match, Reason::RequirementMet)
    } else {
        (MatchState::Mismatch, Reason::AboveMaximum)
    };
    UnitPriceAssessment {
        state,
        reason,
        evidence: Some(offer.evidence(prices.as_of - offer.observed_at, rounded)),
    }
}

fn exclusion(offer: &SaleOffer, age: TimeDelta, max_age: TimeDelta) -> Option<Reason> {
    if age > max_age {
        return Some(Reason::StaleSalePrice);
    }
    match offer.availability {
        Availability::Unavailable => Some(Reason::OfferUnavailable),
        Availability::Unknown => Some(Reason::OfferAvailabilityUnknown),
        Availability::Available if offer.conditional => Some(Reason::ConditionalOffer),
        Availability::Available => None,
    }
}
