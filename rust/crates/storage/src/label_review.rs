use labeldiff_domain::LabelSnapshot;
use serde_json::Value;
use sqlx::{
    PgPool,
    types::{Json, Uuid},
};

use crate::ReviewError;

#[derive(sqlx::FromRow)]
pub struct LabelReview {
    pub details: Value,
    pub snapshot: Option<Json<LabelSnapshot>>,
    pub comparison: Option<Json<LabelSnapshot>>,
}

pub async fn label_review(
    pool: &PgPool,
    observation: Uuid,
    compare: Option<Uuid>,
) -> Result<LabelReview, ReviewError> {
    let row = sqlx::query_as::<_, LabelReview>(
        "SELECT jsonb_build_object('id', o.id, 'version_id', v.id, 'source', s.name,
                    'source_kind', o.source_kind, 'raw_record_ref', o.raw_record_ref,
                    'observed_on', o.observed_on, 'observed_at', o.observed_at,
                    'publication_hold', s.publication_hold_reason,
                    'contribution', (SELECT jsonb_build_object('notes', c.notes,
                                           'reference_observation_id', c.reference_observation_id,
                                           'consent_version', c.consent_version)
                                     FROM contributions c WHERE c.observation_id = o.id),
                    'decision', (SELECT jsonb_build_object('action', r.action, 'reviewer', r.reviewer, 'reason', r.reason,
                                      'replaces_observation_id', r.replaces_observation_id, 'recorded_at', r.decided_at)
                                 FROM observation_reviews r WHERE r.observation_id = o.id),
                    'partial_flag', (SELECT jsonb_build_object('action', 'flag_partial', 'reviewer', f.reviewer,
                                        'reason', f.reason, 'recorded_at', f.flagged_at)
                                     FROM observation_review_flags f WHERE f.observation_id = o.id),
                    'claims', COALESCE((SELECT jsonb_agg(jsonb_build_object('field', f.field, 'raw', f.raw_value,
                                  'observation_id', claim_source.id, 'record_ref', claim_source.raw_record_ref,
                                  'evidence', COALESCE((SELECT jsonb_agg(jsonb_build_object('reference', e.asset_ref,
                                       'media_type', e.media_type, 'rights', e.rights) ORDER BY e.asset_ref)
                                       FROM evidence_assets e WHERE e.observation_id = claim_source.id), '[]'::jsonb))
                                  ORDER BY f.field)
                              FROM version_claim_links l JOIN field_claims f ON f.id = l.claim_id
                              JOIN observations claim_source ON claim_source.id = f.observation_id
                              WHERE l.observation_id = o.id), '[]'::jsonb),
                    'comparisons', COALESCE((SELECT jsonb_agg(to_jsonb(c) ORDER BY c.recorded_at DESC, c.observation_id)
                              FROM (SELECT r.observation_id, ov.label_version_id AS version_id, r.decided_at AS recorded_at
                                    FROM observation_reviews r JOIN observation_versions ov USING (observation_id)
                                    JOIN catalog_reviewed_observations cr ON cr.review_id = r.id
                                    WHERE r.trade_item_id = o.trade_item_id AND r.observation_id <> o.id AND cr.active
                                    ORDER BY (r.observation_id = $2) DESC NULLS LAST, r.decided_at DESC, r.observation_id
                                    LIMIT 20) c), '[]'::jsonb)
                ) AS details, v.snapshot, comparison.snapshot AS comparison
         FROM observations o JOIN sources s ON s.id = o.source_id
         LEFT JOIN observation_versions ov ON ov.observation_id = o.id
         LEFT JOIN label_versions v ON v.id = ov.label_version_id
         LEFT JOIN LATERAL (SELECT prior.snapshot FROM observation_reviews r
             JOIN catalog_reviewed_observations cr ON cr.review_id = r.id
             JOIN label_versions prior ON prior.id = cr.label_version_id
             WHERE r.observation_id = $2 AND r.trade_item_id = o.trade_item_id AND r.observation_id <> o.id
         ) comparison ON true
         WHERE o.id = $1 AND NOT EXISTS (SELECT FROM withdrawn_contributions w WHERE w.observation_id = o.id)",
    ).bind(observation).bind(compare).fetch_optional(pool).await?.ok_or(ReviewError::NotFound)?;
    if compare.is_some() && row.comparison.is_none() {
        return Err(ReviewError::NotFound);
    }
    Ok(row)
}
