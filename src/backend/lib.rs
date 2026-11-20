mod repositories;
mod router;
mod routes;
mod usecases;
mod utils;

#[path = "../backend-audits/app.rs"]
pub mod audit_app;

use reqwest::{Client, redirect::Policy};
use std::{env, path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::Semaphore;

#[derive(Clone)]
struct AppState {
    vault_address: String,
    client: Client,
    audit_path: PathBuf,
    requests: Arc<Semaphore>,
    audit_jobs: Arc<Semaphore>,
}

#[derive(Clone)]
struct UiState {
    vault_address: String,
    vault_audit_address: String,
    client: Client,
    requests: Arc<Semaphore>,
}

pub fn create_ui_app() -> reqwest::Result<axum::Router> {
    let frontend_directory =
        env::var("FRONTEND_DIRECTORY").unwrap_or_else(|_| "src/frontend/dist".into());
    let vault_address =
        env::var("VAULTEMORT_APP_VALUT_ADDR").unwrap_or_else(|_| "http://127.0.0.1:8003".into());
    let vault_audit_address = env::var("VAULTEMORT_APP_VAULT_AUDIT_ADDR")
        .unwrap_or_else(|_| "http://127.0.0.1:8002".into());

    let state = UiState {
        vault_address: vault_address.trim_end_matches('/').to_owned(),
        vault_audit_address: vault_audit_address.trim_end_matches('/').to_owned(),
        client: create_http_client()?,
        requests: Arc::new(Semaphore::new(16)),
    };

    Ok(router::frontend(state, frontend_directory))
}

fn create_http_client() -> reqwest::Result<Client> {
    Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(60))
        .build()
}

pub async fn shutdown_signal() {
    let mut terminate =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();

    tokio::select! {
        _ = tokio::signal::ctrl_c() => {},
        _ = terminate.recv() => {},
    }
}
