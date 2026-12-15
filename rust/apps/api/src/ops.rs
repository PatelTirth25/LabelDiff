use std::sync::atomic::{AtomicU64, Ordering};

use axum::{
    Json, Router,
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::get,
};
use labeldiff_storage::PgPool;
use serde_json::json;

static REQUESTS: AtomicU64 = AtomicU64::new(0);
static CLIENT_ERRORS: AtomicU64 = AtomicU64::new(0);
static SERVER_ERRORS: AtomicU64 = AtomicU64::new(0);

pub fn router(pool: Option<PgPool>) -> Router {
    Router::new()
        .route("/ops/metrics", get(metrics))
        .with_state(pool)
}

pub async fn observe(request: Request, next: Next) -> Response {
    // Probes and scrapes do not contribute to the traffic counters.
    let count = request.uri().path().starts_with("/v1/");
    let response = next.run(request).await;
    if count {
        REQUESTS.fetch_add(1, Ordering::Relaxed);
        if response.status().is_client_error() {
            CLIENT_ERRORS.fetch_add(1, Ordering::Relaxed);
        } else if response.status().is_server_error() {
            SERVER_ERRORS.fetch_add(1, Ordering::Relaxed);
        }
    }
    response
}

async fn metrics(State(pool): State<Option<PgPool>>) -> impl IntoResponse {
    let queue = match pool {
        Some(pool) => labeldiff_storage::queue_metrics(&pool).await,
        None => None,
    };
    let status = if queue.is_some() {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({
            "http": {
                "requests": REQUESTS.load(Ordering::Relaxed),
                "client_errors": CLIENT_ERRORS.load(Ordering::Relaxed),
                "server_errors": SERVER_ERRORS.load(Ordering::Relaxed),
            },
            "queue": queue
        })),
    )
}
