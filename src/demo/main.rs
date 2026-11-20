use axum::{Json, Router, extract::State, http::header, routing::get};
use serde_json::{Value, json};
use std::env;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let secrets = json!({
        "SECRET_DEMO_VALUE": env::var("SECRET_DEMO_VALUE")?,
        "SECRET_DEMO_API_KEY": env::var("SECRET_DEMO_API_KEY")?,
    });

    let app = Router::new()
        .route("/", get(show_secrets))
        .route("/health", get(|| async { "ok" }))
        .with_state(secrets);

    let listener = TcpListener::bind("0.0.0.0:8000").await?;
    println!("Vault demo listening on port 8000");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn show_secrets(State(secrets): State<Value>) -> impl axum::response::IntoResponse {
    ([(header::CACHE_CONTROL, "no-store")], Json(secrets))
}
