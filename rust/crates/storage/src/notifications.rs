use chrono::{DateTime, NaiveDate, Utc};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, types::Uuid};

use crate::saved_specs::CapturedResult;

#[derive(sqlx::FromRow)]
pub(crate) struct Previous {
    pub id: Uuid,
    pub evaluated_at: DateTime<Utc>,
    state: String,
    details: Value,
    label_version_ids: Vec<Uuid>,
    observation_ids: Vec<Uuid>,
}

pub(crate) struct Change {
    kind: &'static str,
    price_crossing: Option<&'static str>,
}

impl Change {
    pub fn retracted() -> Self {
        Self {
            kind: "evidence_retracted",
            price_crossing: None,
        }
    }
}

impl Previous {
    pub fn compare(&self, next: &CapturedResult, corrected: bool) -> Option<Change> {
        let price_crossing = price_crossing(&self.details, &next.details);
        let state_change = match (self.state.as_str(), next.state) {
            ("match", "mismatch") => Some("match_lost"),
            ("mismatch" | "unknown", "match") => Some("match_gained"),
            ("match" | "mismatch", "unknown") => Some("became_unknown"),
            ("unknown", "mismatch") => Some("became_mismatch"),
            _ => None,
        };
        let corrected = corrected
            && (self.label_version_ids != next.label_version_ids
                || self.observation_ids != next.observation_ids);
        let kind = if corrected {
            "evidence_corrected"
        } else if let Some(kind) = state_change {
            kind
        } else if price_crossing.is_some() {
            "price_crossed"
        } else {
            return None;
        };
        Some(Change {
            kind,
            price_crossing,
        })
    }
}

fn price_crossing(previous: &Value, next: &Value) -> Option<&'static str> {
    let rules = next.pointer("/evaluation/versions/0/rules")?.as_array()?;
    rules.iter().find_map(|rule| {
        let id = rule["requirement_id"].as_str()?;
        match (price_state(previous, id)?, price_state(next, id)?) {
            ("match", "mismatch") => Some("over_budget"),
            ("mismatch", "match") => Some("within_budget"),
            _ => None,
        }
    })
}

fn price_state<'a>(result: &'a Value, id: &str) -> Option<&'a str> {
    let versions = result["evaluation"]["versions"].as_array()?;
    let mut states = versions.iter().map(|version| {
        let rule = version["rules"]
            .as_array()?
            .iter()
            .find(|rule| rule["requirement_id"] == id)?;
        let state = rule["state"].as_str()?;
        (rule["price"].is_object() && matches!(state, "match" | "mismatch")).then_some(state)
    });
    let state = states.next()??;
    states.all(|other| other == Some(state)).then_some(state)
}

pub(crate) async fn previous(
    conn: &mut PgConnection,
    version: Uuid,
    item: Uuid,
) -> Result<Option<Previous>, sqlx::Error> {
    sqlx::query_as(
        "SELECT e.id, e.evaluated_at, m.state, m.details, m.label_version_ids, m.observation_ids
         FROM match_evaluations e JOIN match_results m ON m.evaluation_id = e.id
         WHERE e.spec_version_id = $1 AND m.trade_item_id = $2
         ORDER BY e.evaluated_at DESC, e.id DESC LIMIT 1",
    )
    .bind(version)
    .bind(item)
    .fetch_optional(conn)
    .await
}

pub(crate) async fn record(
    conn: &mut PgConnection,
    version: Uuid,
    item: Uuid,
    prior: Uuid,
    evaluation: Option<Uuid>,
    change: Change,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO spec_notifications
             (spec_version_id, trade_item_id, previous_evaluation_id, evaluation_id, kind, price_crossing)
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING",
    )
    .bind(version)
    .bind(item)
    .bind(prior)
    .bind(evaluation)
    .bind(change.kind)
    .bind(change.price_crossing)
    .execute(conn)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub struct Notification {
    pub id: Uuid,
    pub spec_id: Uuid,
    pub spec_version_id: Uuid,
    pub spec_name: String,
    pub item_id: Uuid,
    pub product_name: Option<String>,
    pub evaluation_id: Option<Uuid>,
    pub kind: String,
    pub previous_state: Option<String>,
    pub state: Option<String>,
    pub reason: Option<String>,
    pub price_crossing: Option<String>,
    pub observed_on: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
    pub read_at: Option<DateTime<Utc>>,
}

pub async fn list(
    pool: &PgPool,
    owner: Uuid,
    after: Option<Uuid>,
) -> Result<Vec<Notification>, sqlx::Error> {
    sqlx::query_as(
        "SELECT n.id, v.spec_id, v.id AS spec_version_id, v.specification ->> 'name' AS spec_name,
                n.trade_item_id AS item_id, p.brand || ' ' || p.family AS product_name,
                current.evaluation_id,
                CASE WHEN current.evaluation_id IS NULL THEN 'evidence_retracted' ELSE n.kind END AS kind,
                previous.state AS previous_state, current.state,
                CASE WHEN current.state = 'unknown' AND jsonb_path_exists(
                    current.details, '$.evaluation.versions[*].rules[*] ? (@.reason == \"stale_sale_price\")'
                ) THEN 'stale_sale_price' ELSE current.details #>> '{evaluation,reason}' END AS reason,
                CASE WHEN current.evaluation_id IS NOT NULL THEN n.price_crossing END AS price_crossing,
                COALESCE(
                    (SELECT max((price.observed_at AT TIME ZONE 'UTC')::date)
                     FROM price_observations price WHERE price.id = ANY(current.price_observation_ids)),
                    (SELECT max(COALESCE(o.observed_on, (o.observed_at AT TIME ZONE 'UTC')::date))
                     FROM observations o WHERE o.id = ANY(current.observation_ids))
                ) AS observed_on,
                n.created_at, n.read_at
         FROM spec_notifications n
         JOIN purchase_spec_versions v ON v.id = n.spec_version_id
         JOIN purchase_specs s ON s.id = v.spec_id AND s.owner_id = $1 AND s.deleted_at IS NULL
         LEFT JOIN catalog_products p ON p.id = n.trade_item_id
         LEFT JOIN visible_saved_match_results current ON current.evaluation_id = n.evaluation_id
             AND current.trade_item_id = n.trade_item_id
         LEFT JOIN visible_saved_match_results previous ON previous.evaluation_id = n.previous_evaluation_id
             AND previous.trade_item_id = n.trade_item_id
         WHERE $2 IS NULL OR (n.created_at, n.id) < (
             SELECT anchor.created_at, anchor.id FROM spec_notifications anchor
             JOIN purchase_spec_versions av ON av.id = anchor.spec_version_id
             JOIN purchase_specs a ON a.id = av.spec_id AND a.owner_id = $1 AND a.deleted_at IS NULL
             WHERE anchor.id = $2
         )
         ORDER BY n.created_at DESC, n.id DESC LIMIT 21",
    )
    .bind(owner)
    .bind(after)
    .fetch_all(pool)
    .await
}

pub async fn mark_read(pool: &PgPool, owner: Uuid, id: Uuid) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE spec_notifications n SET read_at = COALESCE(n.read_at, clock_timestamp())
         FROM purchase_spec_versions v JOIN purchase_specs s ON s.id = v.spec_id
         WHERE n.id = $1 AND s.owner_id = $2 AND s.deleted_at IS NULL AND n.spec_version_id = v.id",
    )
    .bind(id)
    .bind(owner)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}
