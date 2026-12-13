use chrono::{DateTime, Utc};
use labeldiff_domain::{ProductCategory, SourceTimestamp, TradeItemId};
use serde_json::Value;
use sqlx::{PgConnection, types::Uuid};

#[derive(Debug, Clone, Copy)]
pub enum SourceKind {
    SourceAssertion,
    LabelTranscription,
}

impl SourceKind {
    const fn code(self) -> &'static str {
        match self {
            Self::SourceAssertion => "source_assertion",
            Self::LabelTranscription => "label_transcription",
        }
    }
}

#[derive(Debug)]
pub struct EvidenceRef {
    pub asset_ref: String,
    pub media_type: String,
    pub rights: String,
}

#[derive(Debug)]
pub struct ObservationInput {
    pub record_key: String,
    pub revision_key: String,
    pub raw_record_ref: String,
    pub source_kind: SourceKind,
    pub category: Option<ProductCategory>,
    pub observed: Option<SourceTimestamp>,
    pub source_modified_at: Option<DateTime<Utc>>,
    pub retrieved_at: DateTime<Utc>,
    pub evidence: Vec<EvidenceRef>,
    pub claims: Vec<(String, Value)>,
}

pub(crate) async fn observation_exists(
    conn: &mut PgConnection,
    source: Uuid,
    input: &ObservationInput,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM observations WHERE source_id = $1
                        AND source_record_key = $2 AND revision_key = $3)",
    )
    .bind(source)
    .bind(&input.record_key)
    .bind(&input.revision_key)
    .fetch_one(conn)
    .await
}

/// Appends one source revision and its evidence inside the caller's transaction.
pub async fn append_observation(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    item: TradeItemId,
    source: Uuid,
    input: &ObservationInput,
) -> Result<Option<Uuid>, sqlx::Error> {
    let (observed_on, observed_at) = match input.observed {
        Some(SourceTimestamp::Date(date)) => (Some(date), None),
        Some(SourceTimestamp::Instant(instant)) => (None, Some(instant)),
        None => (None, None),
    };
    let observation = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO observations (
             trade_item_id, source_id, source_record_key, revision_key, raw_record_ref, source_kind,
             observed_on, observed_at, source_modified_at, retrieved_at, category
         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         ON CONFLICT (source_id, source_record_key, revision_key) DO NOTHING RETURNING id",
    )
    .bind(item.as_uuid())
    .bind(source)
    .bind(&input.record_key)
    .bind(&input.revision_key)
    .bind(&input.raw_record_ref)
    .bind(input.source_kind.code())
    .bind(observed_on)
    .bind(observed_at)
    .bind(input.source_modified_at)
    .bind(input.retrieved_at)
    .bind(input.category.map(ProductCategory::code))
    .fetch_optional(&mut **tx)
    .await?;
    let Some(observation) = observation else {
        return Ok(None);
    };

    for asset in &input.evidence {
        sqlx::query(
            "INSERT INTO evidence_assets (observation_id, asset_ref, media_type, rights)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(observation)
        .bind(&asset.asset_ref)
        .bind(&asset.media_type)
        .bind(&asset.rights)
        .execute(&mut **tx)
        .await?;
    }
    for (field, raw_value) in &input.claims {
        sqlx::query(
            "INSERT INTO field_claims (observation_id, trade_item_id, field, raw_value)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(observation)
        .bind(item.as_uuid())
        .bind(field)
        .bind(raw_value)
        .execute(&mut **tx)
        .await?;
    }
    Ok(Some(observation))
}
