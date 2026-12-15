use std::{env, error::Error, net::SocketAddr};

use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use labeldiff_storage::PgPool;
use serde_json::{Value, json};
use tokio::{net::TcpListener, signal};
use tracing_subscriber::{
    filter::{EnvFilter, LevelFilter, filter_fn},
    prelude::*,
};

mod catalog;
mod consumer_session;
mod contracts;
mod contribution;
mod digest;
mod evidence;
mod evidence_files;
mod http;
mod imports;
mod integrations;
mod label_review;
mod notifications;
mod ocr_review;
mod ops;
mod pricing_commands;
mod proposal;
mod proposal_validation;
mod review;
mod review_session;
mod saved_specs;
mod spec_draft;
mod worker;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let log_filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::INFO.into())
        .from_env_lossy();
    // Emit only application events. Dependency diagnostics can include session
    // internals, connection settings or request values when trace is enabled.
    let safe_targets = filter_fn(|metadata| metadata.target().starts_with("labeldiff_api"));
    tracing_subscriber::registry()
        .with(log_filter)
        .with(tracing_subscriber::fmt::layer().with_filter(safe_targets))
        .init();

    let mut args = env::args_os().skip(1);
    match args.next() {
        None => serve().await,
        Some(command) if command == "migrate" && args.next().is_none() => migrate().await,
        Some(command) if command == "openapi" && args.next().is_none() => {
            println!("{}", serde_json::to_string_pretty(&contracts::openapi())?);
            Ok(())
        }
        Some(command) if command == "proposal-schema" && args.next().is_none() => {
            println!(
                "{}",
                serde_json::to_string_pretty(&contracts::proposal_schema())?
            );
            Ok(())
        }
        Some(command) if command == "validate-proposals" && args.next().is_none() => {
            proposal_validation::validate_lines(std::io::stdin().lock(), std::io::stdout().lock())?;
            Ok(())
        }
        Some(command) if command == "validate-spec" && args.next().is_none() => {
            pricing_commands::validate_spec()
        }
        Some(command) if command == "record-price" && args.next().is_none() => {
            pricing_commands::record_price().await
        }
        Some(command) if command == "import-receipts" || command == "receipt-status" => {
            let reference = args.next().ok_or("receipt commands require a rights reference or source key")?;
            if args.next().is_some() { return Err("receipt commands take one reference".into()); }
            pricing_commands::receipt_command(
                command.to_str().ok_or("invalid receipt command")?,
                reference.to_str().ok_or("invalid receipt reference")?,
            ).await
        }
        Some(command) if command == "worker" => match args.next() {
            None => worker::run(false).await,
            Some(flag) if flag == "--once" && args.next().is_none() => worker::run(true).await,
            _ => Err("usage: labeldiff-api worker [--once]".into()),
        },
        Some(_) => {
            Err("usage: labeldiff-api [migrate|openapi|proposal-schema|validate-proposals|validate-spec|record-price|import-receipts RIGHTS_REF|receipt-status SOURCE|worker [--once]]".into())
        }
    }
}

async fn serve() -> Result<(), Box<dyn Error>> {
    let bind_addr = match env::var("API_BIND_ADDR") {
        Ok(value) => value
            .parse()
            .map_err(|_| "API_BIND_ADDR must be an IP address and port")?,
        Err(env::VarError::NotPresent) => SocketAddr::from(([127, 0, 0, 1], 8080)),
        Err(env::VarError::NotUnicode(_)) => return Err("API_BIND_ADDR must be valid UTF-8".into()),
    };

    let pool = database_pool()?;
    let public = router(pool.clone())
        .merge(catalog::router(pool.clone()))
        .merge(evidence::public_router(pool.clone()));
    let mut app = configure_private_routes(public, pool.clone(), bind_addr)?;
    if bind_addr.ip().is_loopback() {
        app = app.merge(ops::router(pool.clone()));
    }
    let app = app.layer(axum::middleware::from_fn(ops::observe));
    let listener = TcpListener::bind(bind_addr)
        .await
        .map_err(|error| format!("could not bind API to {bind_addr}: {error}"))?;
    let address = listener.local_addr()?;
    tracing::info!(%address, "LabelDiff API listening");

    let result = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await;
    if let Some(pool) = pool {
        pool.close().await;
    }
    result?;
    Ok(())
}

fn configure_private_routes(
    mut app: Router,
    pool: Option<PgPool>,
    bind_addr: SocketAddr,
) -> Result<Router, &'static str> {
    if !bind_addr.ip().is_loopback() {
        return Ok(app);
    }
    match env::var("APP_ENV").as_deref() {
        Ok("staging") => return Ok(app.merge(consumer_session::router(pool, true))),
        Ok("local" | "test") => {}
        _ => return Ok(app),
    }
    app = app.merge(consumer_session::router(pool.clone(), false));
    let import = local_token("INTERNAL_IMPORT_TOKEN")?;
    let review = local_token("REVIEWER_TOKEN")?;
    if import.is_some() && import == review {
        return Err("INTERNAL_IMPORT_TOKEN and REVIEWER_TOKEN must be distinct");
    }
    if let Some(token) = import {
        app = app.merge(imports::router(pool.clone(), token));
    }
    if let Some(token) = review {
        let reviewer = match env::var("REVIEWER_ID") {
            Ok(value) if proposal::valid_text(&value, 128) => value.trim().to_owned(),
            Err(env::VarError::NotPresent) => "local-reviewer".into(),
            _ => return Err("REVIEWER_ID must be nonempty UTF-8 up to 128 bytes"),
        };
        app = app.merge(review::router(pool, token, reviewer));
    }
    Ok(app)
}

fn local_token(name: &str) -> Result<Option<http::LocalToken>, &'static str> {
    match env::var(name) {
        Ok(value) if !value.is_empty() => http::LocalToken::new(&value).map(Some),
        Ok(_) | Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => Err("local API token must be valid UTF-8"),
    }
}

fn database_pool() -> Result<Option<PgPool>, &'static str> {
    match env::var("DATABASE_URL") {
        Ok(url) if !url.is_empty() => labeldiff_storage::connect_lazy(&url).map(Some),
        Ok(_) | Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => Err("DATABASE_URL must be valid UTF-8"),
    }
}

async fn migrate() -> Result<(), Box<dyn Error>> {
    if !matches!(
        env::var("APP_ENV").as_deref(),
        Ok("local" | "test" | "staging")
    ) {
        return Err("set APP_ENV=local, APP_ENV=test or APP_ENV=staging to run migrations".into());
    }

    let pool = database_pool()?.ok_or("DATABASE_URL is required to run migrations")?;
    let result = labeldiff_storage::migrate(&pool).await;
    pool.close().await;
    result?;
    tracing::info!("PostgreSQL migrations are up to date");
    Ok(())
}

async fn shutdown_signal() {
    let interrupt = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = interrupt => {},
        () = terminate => {},
    }
    tracing::info!("Shutting down LabelDiff");
}

fn router(pool: Option<PgPool>) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .with_state(pool)
}

async fn healthz() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

async fn readyz(State(pool): State<Option<PgPool>>) -> (StatusCode, Json<Value>) {
    if let Some(pool) = pool
        && labeldiff_storage::is_ready(&pool).await
    {
        (StatusCode::OK, Json(json!({ "status": "ok" })))
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "unavailable" })),
        )
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode, header::CONTENT_TYPE},
    };
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::router;

    #[tokio::test]
    async fn public_bind_omits_private_routes() {
        let app =
            super::configure_private_routes(router(None), None, "0.0.0.0:8080".parse().unwrap())
                .unwrap();
        for (method, uri) in [
            ("GET", "/admin/v1/review-tasks"),
            ("POST", "/admin/v1/session"),
            ("POST", "/internal/v1/import-runs"),
            ("GET", "/v1/notifications"),
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(uri)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{uri}");
        }
    }

    #[tokio::test]
    async fn healthz_returns_json() {
        let request = Request::get("/healthz").body(Body::empty()).unwrap();
        let response = router(None).oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[CONTENT_TYPE], "application/json");
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload, json!({ "status": "ok" }));
    }

    #[tokio::test]
    async fn unknown_path_returns_not_found() {
        let request = Request::get("/missing").body(Body::empty()).unwrap();
        let response = router(None).oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn readyz_returns_unavailable_without_a_pool() {
        let request = Request::get("/readyz").body(Body::empty()).unwrap();
        let response = router(None).oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload, json!({ "status": "unavailable" }));
    }
}
