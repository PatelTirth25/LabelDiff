use serde::Serialize;
use uuid::Uuid;

use super::{
    IngredientPresence, IngredientTerm, OfferSet, PriceEvidence, PurchaseSpec, Requirement,
    Texture, ThresholdOperator, evaluate_unit_price, listed_ingredient,
};
use crate::{
    LabelSnapshot, NonNegativeDecimal, NutrientReference, NutrientUnit, Preparation, normalize_name,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum MatchState {
    Match,
    Mismatch,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum EvaluationReason {
    RequirementMet,
    ValueDiffers,
    BelowMinimum,
    AboveMaximum,
    MissingDeclaration,
    MissingEvidence,
    UnreviewedEvidence,
    SourceAssertion,
    UnsupportedTexture,
    IncompatibleNutritionBasis,
    InvalidNutritionValue,
    IncompleteIngredientPanel,
    AmbiguousIngredient,
    PriceEvidenceRequired,
    MissingNetQuantity,
    UnsupportedPackUnit,
    InvalidNetQuantity,
    MissingSalePrice,
    StaleSalePrice,
    OfferUnavailable,
    OfferAvailabilityUnknown,
    ConditionalOffer,
    OfferLimitExceeded,
    LabelLimitExceeded,
    AllRulesMatch,
    RuleMismatch,
    RuleUnknown,
    AllVersionsMatch,
    AllVersionsMismatch,
    CompetingVersions,
    NoVersions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum EvidenceQuality {
    Unreviewed,
    ReviewedSourceAssertion,
    ReviewedLabel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ClaimEvidence {
    pub observation_id: Uuid,
    pub claim_id: Option<Uuid>,
    pub quality: EvidenceQuality,
}

#[derive(Debug, Clone, Copy)]
pub struct IngredientEvidence {
    pub claim: ClaimEvidence,
    /// The reviewer checked that this is the complete ingredient declaration.
    pub complete: bool,
}

#[derive(Debug)]
pub struct VersionEvidence<'a> {
    pub version_id: Uuid,
    pub snapshot: &'a LabelSnapshot,
    pub texture: Option<(&'a str, ClaimEvidence)>,
    pub ingredients: Option<IngredientEvidence>,
    pub quantity: Option<ClaimEvidence>,
    /// Provenance of the exact as-sold per-100-g protein declaration in the snapshot.
    pub protein: Option<ClaimEvidence>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(untagged)]
pub enum RuleValue {
    Texture(Texture),
    Grams(NonNegativeDecimal),
    Listed(bool),
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RuleResult {
    pub requirement_id: String,
    pub state: MatchState,
    pub reason: EvaluationReason,
    pub observed: Option<RuleValue>,
    pub evidence: Option<ClaimEvidence>,
    pub price: Option<PriceEvidence>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Evaluation {
    pub version_id: Uuid,
    pub taxonomy_version: u16,
    pub state: MatchState,
    pub reason: EvaluationReason,
    pub rules: Vec<RuleResult>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ItemEvaluation {
    pub state: MatchState,
    pub reason: EvaluationReason,
    pub versions: Vec<Evaluation>,
}

/// Evaluate an exact reviewed version selected by the caller.
pub fn evaluate_version(spec: &PurchaseSpec, version: &VersionEvidence<'_>) -> Evaluation {
    evaluate_version_with_prices(spec, version, None)
}

fn evaluate_version_with_prices(
    spec: &PurchaseSpec,
    version: &VersionEvidence<'_>,
    prices: Option<OfferSet<'_>>,
) -> Evaluation {
    let rules: Vec<_> = spec
        .requirements()
        .iter()
        .map(|rule| {
            if let (Requirement::PricePerKg { value, .. }, Some(context), Some(prices)) =
                (rule, spec.price_context(), prices)
            {
                return budget(rule.id(), *value, context, version, prices);
            }
            evaluate_rule(rule, version)
        })
        .collect();
    let (state, reason) = if rules.iter().any(|rule| rule.state == MatchState::Mismatch) {
        (MatchState::Mismatch, EvaluationReason::RuleMismatch)
    } else if rules.iter().any(|rule| rule.state == MatchState::Unknown) {
        (MatchState::Unknown, EvaluationReason::RuleUnknown)
    } else {
        (MatchState::Match, EvaluationReason::AllRulesMatch)
    };
    Evaluation {
        version_id: version.version_id,
        taxonomy_version: super::INGREDIENT_TAXONOMY_VERSION,
        state,
        reason,
        rules,
    }
}

/// The caller supplies every plausible active version on the selected item in the spec's category.
pub fn evaluate_item(spec: &PurchaseSpec, candidates: &[VersionEvidence<'_>]) -> ItemEvaluation {
    evaluate_item_with_prices(spec, candidates, None)
}

pub fn evaluate_item_with_prices(
    spec: &PurchaseSpec,
    candidates: &[VersionEvidence<'_>],
    prices: Option<OfferSet<'_>>,
) -> ItemEvaluation {
    let versions: Vec<_> = candidates
        .iter()
        .map(|version| evaluate_version_with_prices(spec, version, prices))
        .collect();
    let (state, reason) = match versions.first() {
        None => (MatchState::Unknown, EvaluationReason::NoVersions),
        Some(first) if versions.iter().any(|version| version.state != first.state) => {
            (MatchState::Unknown, EvaluationReason::CompetingVersions)
        }
        Some(first) => match first.state {
            MatchState::Match => (MatchState::Match, EvaluationReason::AllVersionsMatch),
            MatchState::Mismatch => (MatchState::Mismatch, EvaluationReason::AllVersionsMismatch),
            MatchState::Unknown => (MatchState::Unknown, EvaluationReason::RuleUnknown),
        },
    };
    ItemEvaluation {
        state,
        reason,
        versions,
    }
}

fn evaluate_rule(rule: &Requirement, version: &VersionEvidence<'_>) -> RuleResult {
    let tested = match rule {
        Requirement::Texture { value, .. } => texture(*value, version),
        Requirement::Protein { op, value, .. } => protein(*op, *value, version),
        Requirement::ListedAddedSugar { value, .. } => {
            ingredient(IngredientTerm::AddedSugar, *value, version)
        }
        Requirement::ListedPalmOil { value, .. } => {
            ingredient(IngredientTerm::PalmOil, *value, version)
        }
        Requirement::PricePerKg { .. } => Err((EvaluationReason::PriceEvidenceRequired, None)),
    };
    let (state, reason, observed, evidence) = match tested {
        Ok((true, _, observed, evidence)) => (
            MatchState::Match,
            EvaluationReason::RequirementMet,
            Some(observed),
            Some(evidence),
        ),
        Ok((false, reason, observed, evidence)) => {
            (MatchState::Mismatch, reason, Some(observed), Some(evidence))
        }
        Err((reason, evidence)) => (MatchState::Unknown, reason, None, evidence),
    };
    RuleResult {
        requirement_id: rule.id().into(),
        state,
        reason,
        observed,
        evidence,
        price: None,
    }
}

fn budget(
    id: &str,
    value: u32,
    context: &super::PriceContext,
    version: &VersionEvidence<'_>,
    prices: OfferSet<'_>,
) -> RuleResult {
    let quantity = version.snapshot.claims().net_quantity;
    if quantity.is_some()
        && let Err((reason, evidence)) = require_reviewed(version.quantity)
    {
        return RuleResult {
            requirement_id: id.into(),
            state: MatchState::Unknown,
            reason,
            observed: None,
            evidence,
            price: None,
        };
    }
    let result = evaluate_unit_price(value, context, quantity, prices);
    RuleResult {
        requirement_id: id.into(),
        state: result.state,
        reason: result.reason,
        observed: None,
        evidence: version.quantity,
        price: result.evidence,
    }
}

type RuleCheck = Result<
    (bool, EvaluationReason, RuleValue, ClaimEvidence),
    (EvaluationReason, Option<ClaimEvidence>),
>;

fn require_reviewed(
    evidence: Option<ClaimEvidence>,
) -> Result<ClaimEvidence, (EvaluationReason, Option<ClaimEvidence>)> {
    let evidence = evidence.ok_or((EvaluationReason::MissingEvidence, None))?;
    match evidence.quality {
        EvidenceQuality::ReviewedLabel => Ok(evidence),
        EvidenceQuality::Unreviewed => Err((EvaluationReason::UnreviewedEvidence, Some(evidence))),
        EvidenceQuality::ReviewedSourceAssertion => {
            Err((EvaluationReason::SourceAssertion, Some(evidence)))
        }
    }
}

fn texture(required: Texture, version: &VersionEvidence<'_>) -> RuleCheck {
    let (visible, evidence) = version
        .texture
        .ok_or((EvaluationReason::MissingDeclaration, None))?;
    let evidence = require_reviewed(Some(evidence))?;
    let observed = match normalize_name(visible).as_str() {
        "crunchy" | "extra crunchy" | "chunky" => Texture::Crunchy,
        "smooth" | "creamy" => Texture::Smooth,
        _ => return Err((EvaluationReason::UnsupportedTexture, Some(evidence))),
    };
    Ok((
        observed == required,
        EvaluationReason::ValueDiffers,
        RuleValue::Texture(observed),
        evidence,
    ))
}

fn protein(
    operator: ThresholdOperator,
    required: NonNegativeDecimal,
    version: &VersionEvidence<'_>,
) -> RuleCheck {
    let mut declarations = version
        .snapshot
        .claims()
        .nutrients
        .iter()
        .filter(|claim| claim.code == "protein")
        .peekable();
    if declarations.peek().is_none() {
        return Err((EvaluationReason::MissingDeclaration, None));
    }
    let observed = declarations
        .find(|claim| {
            claim.unit == NutrientUnit::G
                && claim.basis.preparation == Preparation::AsSold
                && claim.basis.reference == NutrientReference::Per100Grams
        })
        .ok_or((EvaluationReason::IncompatibleNutritionBasis, None))?
        .value;
    let evidence = require_reviewed(version.protein)?;
    if observed.as_decimal() > 100.into() {
        return Err((EvaluationReason::InvalidNutritionValue, Some(evidence)));
    }
    let (matches, reason) = match operator {
        ThresholdOperator::Gte => (
            observed.as_decimal() >= required.as_decimal(),
            EvaluationReason::BelowMinimum,
        ),
        ThresholdOperator::Lte => (
            observed.as_decimal() <= required.as_decimal(),
            EvaluationReason::AboveMaximum,
        ),
    };
    Ok((matches, reason, RuleValue::Grams(observed), evidence))
}

fn ingredient(term: IngredientTerm, required: bool, version: &VersionEvidence<'_>) -> RuleCheck {
    let declaration = version
        .snapshot
        .claims()
        .ingredients
        .as_deref()
        .ok_or((EvaluationReason::MissingDeclaration, None))?;
    let evidence = require_reviewed(version.ingredients.map(|entry| entry.claim))?;
    let complete = version.ingredients.is_some_and(|entry| entry.complete);
    let listed = match listed_ingredient(term, declaration, complete) {
        IngredientPresence::Listed => true,
        IngredientPresence::NotListed => false,
        IngredientPresence::Incomplete => {
            return Err((EvaluationReason::IncompleteIngredientPanel, Some(evidence)));
        }
        IngredientPresence::Ambiguous => {
            return Err((EvaluationReason::AmbiguousIngredient, Some(evidence)));
        }
    };
    Ok((
        listed == required,
        EvaluationReason::ValueDiffers,
        RuleValue::Listed(listed),
        evidence,
    ))
}
