use std::{env, path::PathBuf, sync::Arc};

use axum::{Router, extract::DefaultBodyLimit, middleware, routing::post};
use tokio::sync::Semaphore;

use crate::{
    AppState, create_http_client, router::with_response_headers, routes::api,
    utils::middleware::limit_requests,
};

pub fn create_app() -> Result<Router, Box<dyn std::error::Error>> {
    let storage = PathBuf::from(env::var("PERSISTENT_VOLUME_PATH")?);
    let audit_path = env::var("VAULT_AUDIT_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| storage.join("audit/vault.json"));

    let state = AppState {
        vault_address: "http://127.0.0.1:8200".into(),
        audit_path,
        client: create_http_client()?,
        requests: Arc::new(Semaphore::new(16)),
        audit_jobs: Arc::new(Semaphore::new(1)),
    };

    Ok(router(state))
}

pub(crate) fn router(state: AppState) -> Router {
    let routes = Router::new()
        .route("/api/token-usage", post(api::token_usage))
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(
            state.requests.clone(),
            limit_requests,
        ))
        .with_state(state);

    with_response_headers(routes)
}
