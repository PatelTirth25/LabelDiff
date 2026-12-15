//! PostgreSQL connections and schema migrations.

mod catalog;
pub mod contribution;
pub mod digest;
pub mod evidence;
mod identity;
mod import;
mod label;
mod label_review;
pub mod notifications;
mod observation;
pub mod ocr;
pub mod pricing;
pub mod reevaluation;
mod review;
pub mod saved_specs;
pub mod spec_preview;
pub mod watchlist;

use std::time::Duration;

use sqlx::{
    migrate::{MigrateError, Migrator},
    postgres::{PgConnectOptions, PgPoolOptions},
};

pub use sqlx::{PgConnection, PgExecutor, PgPool};

pub async fn consume_spec_quota(
    pool: &PgPool,
    owner: sqlx::types::Uuid,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    for (scope, limit) in [("all".to_owned(), 60), (owner.to_string(), 8)] {
        let count = sqlx::query(
            "INSERT INTO spec_proposal_quota AS q (scope, window_start, used)
             VALUES ($1, date_trunc('hour', statement_timestamp()), 1)
             ON CONFLICT (scope) DO UPDATE SET window_start = EXCLUDED.window_start,
                 used = CASE WHEN q.window_start = EXCLUDED.window_start THEN q.used + 1 ELSE 1 END
             WHERE q.window_start <> EXCLUDED.window_start OR q.used < $2",
        )
        .bind(scope)
        .bind(limit)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if count == 0 {
            return Ok(false);
        }
    }
    tx.commit().await?;
    Ok(true)
}

pub use catalog::{
    CatalogProduct, CatalogVersion, HistoryCursor, ProductCursor, PublishedGtin, published_gtin,
    published_item_exists, published_product, published_versions, search_products,
};

pub use identity::{IdentityResolution, ResolveIdentityError, resolve_gtin};
pub use import::{
    BatchStart, ImportCounts, ImportError, RecordOutcome, begin_batch, finish_import_run,
    start_import_run,
};
pub use label::{RecordLabelError, record_label_candidate};
pub use label_review::{LabelReview, label_review};
pub use observation::{EvidenceRef, ObservationInput, SourceKind, append_observation};
pub use review::{
    IdentityDecision, ObservationDecision, PendingReview, ReviewError, conflict_details,
    pending_reviews, recent_conflict_reviews, review_identity, review_observation,
};

const CONNECTION_TIMEOUT: Duration = Duration::from_secs(2);
const INVALID_DATABASE_URL: &str = "DATABASE_URL must be a valid PostgreSQL URL";
static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

pub fn connect_lazy(database_url: &str) -> Result<PgPool, &'static str> {
    if !(database_url.starts_with("postgres://") || database_url.starts_with("postgresql://")) {
        return Err(INVALID_DATABASE_URL);
    }
    let options: PgConnectOptions = database_url.parse().map_err(|_| INVALID_DATABASE_URL)?;

    Ok(PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(CONNECTION_TIMEOUT)
        .connect_lazy_with(options))
}

pub async fn is_ready(pool: &PgPool) -> bool {
    tokio::time::timeout(CONNECTION_TIMEOUT, sqlx::query("SELECT 1").execute(pool))
        .await
        .is_ok_and(|result| result.is_ok())
}

pub async fn migrate(pool: &PgPool) -> Result<(), &'static str> {
    MIGRATOR.run(pool).await.map_err(|error| match error {
        MigrateError::VersionMismatch(_) => "an applied PostgreSQL migration has changed",
        MigrateError::VersionMissing(_) => "an applied PostgreSQL migration is missing",
        _ => "PostgreSQL migration failed. Check connectivity and migration permissions.",
    })
}
