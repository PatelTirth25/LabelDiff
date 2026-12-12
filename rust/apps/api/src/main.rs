use std::{env, error::Error, net::SocketAddr};

use axum::{Json, Router, routing::get};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tracing_subscriber::filter::{EnvFilter, LevelFilter};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let log_filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::INFO.into())
        .from_env_lossy();
    tracing_subscriber::fmt().with_env_filter(log_filter).init();

    let bind_addr = match env::var("API_BIND_ADDR") {
        Ok(value) => value
            .parse()
            .map_err(|_| "API_BIND_ADDR must be an IP address and port")?,
        Err(env::VarError::NotPresent) => SocketAddr::from(([127, 0, 0, 1], 8080)),
        Err(env::VarError::NotUnicode(_)) => return Err("API_BIND_ADDR must be valid UTF-8".into()),
    };

    let listener = TcpListener::bind(bind_addr)
        .await
        .map_err(|error| format!("could not bind API to {bind_addr}: {error}"))?;
    let address = listener.local_addr()?;
    tracing::info!(%address, "LabelDiff API listening");

    axum::serve(listener, router()).await?;
    Ok(())
}

fn router() -> Router {
    Router::new().route("/healthz", get(healthz))
}

async fn healthz() -> Json<Value> {
    Json(json!({ "status": "ok" }))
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
    async fn healthz_returns_json() {
        let request = Request::get("/healthz").body(Body::empty()).unwrap();
        let response = router().oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[CONTENT_TYPE], "application/json");
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload, json!({ "status": "ok" }));
    }

    #[tokio::test]
    async fn unknown_path_returns_not_found() {
        let request = Request::get("/missing").body(Body::empty()).unwrap();
        let response = router().oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
