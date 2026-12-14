use std::collections::HashSet;

use chrono::{DateTime, NaiveDate, Utc};
use labeldiff_domain::{
    Gtin, LabelClaims, Market, NutrientBasis, NutrientClaim, NutrientReference, NutrientUnit,
    Preparation, ProductCategory, SourceTimestamp, TradeItemIdentity,
};
use labeldiff_storage::{EvidenceRef, ObservationInput, SourceKind};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;

use crate::ocr_review::OcrInput;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposalV1 {
    #[schema(minimum = 1, maximum = 1)]
    schema_version: u16,
    #[schema(min_length = 1, max_length = 512)]
    source_key: String,
    #[schema(min_length = 1, max_length = 480)]
    source_revision: Option<String>,
    retrieved_at: DateTime<Utc>,
    source_modified_at: Option<DateTime<Utc>>,
    observed_on: Option<NaiveDate>,
    observed_at: Option<DateTime<Utc>>,
    source_kind: ProposalSourceKind,
    #[schema(min_length = 1, max_length = 2048)]
    raw_record_ref: String,
    #[schema(pattern = "^([0-9]{8}|[0-9]{12,14})$")]
    gtin: String,
    #[schema(min_length = 1, max_length = 512)]
    brand: String,
    #[schema(min_length = 1, max_length = 512)]
    family: String,
    #[schema(min_length = 1, max_length = 512)]
    variant: String,
    market: ProposalMarket,
    category: Option<ApiCategory>,
    #[schema(min_length = 1, max_length = 128)]
    quantity_raw: String,
    #[schema(max_items = 128)]
    ingredients: Option<Vec<String>>,
    #[schema(max_items = 64)]
    nutrients: Option<Vec<ProposalNutrient>>,
    #[schema(maximum = 4294967295_u64)]
    price_paise: Option<u32>,
    #[schema(max_items = 16)]
    evidence_refs: Option<Vec<ProposalEvidence>>,
    #[schema(max_items = 64)]
    ocr_candidates: Option<Vec<OcrInput>>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum ProposalSourceKind {
    SourceAssertion,
    LabelTranscription,
}

#[derive(Deserialize, ToSchema)]
enum ProposalMarket {
    #[serde(rename = "IN")]
    India,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApiCategory {
    PeanutButter,
    ProteinBars,
}

impl From<ApiCategory> for ProductCategory {
    fn from(category: ApiCategory) -> Self {
        match category {
            ApiCategory::PeanutButter => Self::PeanutButter,
            ApiCategory::ProteinBars => Self::ProteinBars,
        }
    }
}

#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ProposalNutrient {
    #[schema(min_length = 1, max_length = 64)]
    code: String,
    #[schema(pattern = "^[0-9]+(\\.[0-9]+)?$", max_length = 64)]
    value: String,
    unit: ProposalUnit,
    basis: ProposalBasis,
}

#[derive(Clone, Copy, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
enum ProposalUnit {
    G,
    Mg,
    Kcal,
    Kj,
}

#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ProposalBasis {
    preparation: ProposalPreparation,
    reference: ProposalReference,
}

#[derive(Clone, Copy, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum ProposalPreparation {
    AsSold,
    AsPrepared,
}

#[derive(Clone, Copy, Deserialize, Serialize, ToSchema)]
enum ProposalReference {
    #[serde(rename = "per_100g")]
    Per100Grams,
    #[serde(rename = "per_100ml")]
    Per100Milliliters,
    #[serde(rename = "per_serving")]
    PerServing,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ProposalEvidence {
    #[schema(min_length = 1, max_length = 1024)]
    asset_ref: String,
    #[schema(min_length = 1, max_length = 128)]
    media_type: String,
    #[schema(min_length = 1, max_length = 512)]
    rights: String,
}

pub struct PreparedProposal {
    pub gtin: Gtin,
    pub identity: TradeItemIdentity,
    pub observation: ObservationInput,
    pub claims: LabelClaims,
    pub ocr_candidates: Vec<labeldiff_storage::ocr::OcrCandidate>,
}

pub fn valid_text(value: &str, max_bytes: usize) -> bool {
    !value.trim().is_empty() && value.len() <= max_bytes && !value.contains('\0')
}

pub fn hash_json(mut value: Value) -> [u8; 32] {
    value.sort_all_objects();
    Sha256::digest(value.to_string()).into()
}

pub fn prepare_proposal(mut raw: Value) -> Result<PreparedProposal, &'static str> {
    let dto: ProposalV1 = serde_json::from_value(raw.clone()).map_err(|_| "invalid_proposal")?;
    if dto.schema_version != 1 {
        return Err("unsupported_schema_version");
    }
    if !valid_text(&dto.source_key, 512)
        || !valid_text(&dto.raw_record_ref, 2048)
        || !valid_text(&dto.quantity_raw, 128)
        || [&dto.brand, &dto.family, &dto.variant]
            .iter()
            .any(|name| !valid_text(name, 512))
    {
        return Err("invalid_proposal_text");
    }
    let revision_key = match dto.source_revision {
        Some(revision) if valid_text(&revision, 480) => format!("revision:{revision}"),
        Some(_) => return Err("invalid_source_revision"),
        None => {
            raw.as_object_mut()
                .expect("deserialized proposal object")
                .retain(|key, value| key != "retrieved_at" && !value.is_null());
            format!("sha256:{}", hex::encode(hash_json(raw)))
        }
    };
    let observed = match (dto.observed_on, dto.observed_at) {
        (Some(_), Some(_)) => return Err("invalid_observed_time"),
        (Some(day), None) => Some(SourceTimestamp::Date(day)),
        (None, Some(instant)) => Some(SourceTimestamp::Instant(instant)),
        (None, None) => None,
    };
    let source_kind = match dto.source_kind {
        ProposalSourceKind::SourceAssertion => SourceKind::SourceAssertion,
        ProposalSourceKind::LabelTranscription => SourceKind::LabelTranscription,
    };
    let gtin = dto.gtin.parse::<Gtin>().map_err(|error| error.code())?;
    let pack = dto
        .quantity_raw
        .parse()
        .map_err(labeldiff_domain::DomainError::code)?;
    let identity = TradeItemIdentity {
        brand: dto.brand,
        family: dto.family,
        variant: dto.variant,
        market: match dto.market {
            ProposalMarket::India => Market::India,
        },
        pack,
    };
    identity
        .canonicalize()
        .map_err(labeldiff_domain::DomainError::code)?;

    let mut raw_claims = vec![("net_quantity".into(), json!(dto.quantity_raw))];
    if let Some(ingredients) = &dto.ingredients {
        if ingredients.len() > 128 || ingredients.iter().any(|text| !valid_text(text, 2048)) {
            return Err("invalid_ingredient");
        }
        raw_claims.push(("ingredients".into(), json!(ingredients)));
    }
    if let Some(price) = dto.price_paise {
        raw_claims.push(("price_paise".into(), json!(price)));
    }
    let nutrients = dto.nutrients.unwrap_or_default();
    if nutrients.len() > 64 {
        return Err("too_many_nutrients");
    }
    let mut nutrient_claims = Vec::with_capacity(nutrients.len());
    for nutrient in nutrients {
        let claim = nutrient.to_claim()?;
        raw_claims.push((claim.field_key(), json!(nutrient)));
        nutrient_claims.push(claim);
    }
    let claims = LabelClaims {
        net_quantity: Some(pack),
        ingredients: dto.ingredients,
        nutrients: nutrient_claims,
    }
    .canonicalize()
    .map_err(labeldiff_domain::DomainError::code)?;

    let evidence = dto.evidence_refs.unwrap_or_default();
    let mut unique_assets = HashSet::new();
    if evidence.len() > 16
        || evidence.iter().any(|asset| {
            !valid_text(&asset.asset_ref, 1024)
                || !valid_text(&asset.media_type, 128)
                || !valid_text(&asset.rights, 512)
                || !unique_assets.insert(&asset.asset_ref)
        })
    {
        return Err("invalid_evidence_refs");
    }

    let candidates = dto.ocr_candidates.unwrap_or_default();
    if candidates.len() > 64
        || (!candidates.is_empty() && !matches!(source_kind, SourceKind::LabelTranscription))
        || candidates.iter().any(|candidate| !candidate.valid())
    {
        return Err("invalid_ocr_candidate");
    }

    Ok(PreparedProposal {
        gtin,
        identity,
        observation: ObservationInput {
            record_key: dto.source_key,
            revision_key,
            raw_record_ref: dto.raw_record_ref,
            source_kind,
            category: dto.category.map(ProductCategory::from),
            observed,
            source_modified_at: dto.source_modified_at,
            retrieved_at: dto.retrieved_at,
            evidence: evidence
                .into_iter()
                .map(|asset| EvidenceRef {
                    asset_ref: asset.asset_ref,
                    media_type: asset.media_type,
                    rights: asset.rights,
                })
                .collect(),
            claims: raw_claims,
        },
        claims,
        ocr_candidates: candidates
            .into_iter()
            .map(|candidate| labeldiff_storage::ocr::OcrCandidate {
                image_id: candidate.image_id,
                payload: json!(candidate),
            })
            .collect(),
    })
}

impl ProposalNutrient {
    fn to_claim(&self) -> Result<NutrientClaim, &'static str> {
        if !valid_text(&self.code, 64) || !valid_text(&self.value, 64) {
            return Err("invalid_nutrient");
        }
        Ok(NutrientClaim {
            code: self.code.clone(),
            value: self
                .value
                .parse()
                .map_err(labeldiff_domain::DomainError::code)?,
            unit: match self.unit {
                ProposalUnit::G => NutrientUnit::G,
                ProposalUnit::Mg => NutrientUnit::Mg,
                ProposalUnit::Kcal => NutrientUnit::Kcal,
                ProposalUnit::Kj => NutrientUnit::Kj,
            },
            basis: NutrientBasis {
                preparation: match self.basis.preparation {
                    ProposalPreparation::AsSold => Preparation::AsSold,
                    ProposalPreparation::AsPrepared => Preparation::AsPrepared,
                },
                reference: match self.basis.reference {
                    ProposalReference::Per100Grams => NutrientReference::Per100Grams,
                    ProposalReference::Per100Milliliters => NutrientReference::Per100Milliliters,
                    ProposalReference::PerServing => NutrientReference::PerServing,
                },
            },
        })
    }
}
