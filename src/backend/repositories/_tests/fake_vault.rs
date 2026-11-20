use axum::Router;
use reqwest::{Client, redirect::Policy};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use tokio::{net::TcpListener, sync::Semaphore};

use crate::AppState;

pub(crate) async fn app_state_with_fake_vault(vault: Router) -> AppState {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let vault_address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, vault).await.unwrap() });

    app_state(vault_address)
}

pub(crate) async fn app_state_with_unreachable_vault() -> AppState {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let vault_address = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);

    app_state(vault_address)
}

pub(crate) fn temporary_file_path() -> PathBuf {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);

    std::env::temp_dir().join(format!("vaultemort-test-{}-{id}", std::process::id()))
}

// support
fn app_state(vault_address: String) -> AppState {
    AppState {
        vault_address,
        client: Client::builder().redirect(Policy::none()).build().unwrap(),
        audit_path: temporary_file_path(),
        requests: Arc::new(Semaphore::new(16)),
        audit_jobs: Arc::new(Semaphore::new(1)),
    }
}
