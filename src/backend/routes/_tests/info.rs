use axum::{Router, extract::State, http::StatusCode, routing::get};

use super::super::info::{health, ready};
use crate::repositories::_tests::fake_vault::{
    app_state_with_fake_vault, app_state_with_unreachable_vault,
};

#[tokio::test]
async fn reports_health_and_readiness_of_a_running_vault() {
    let vault = Router::new()
        .route("/v1/sys/seal-status", get(|| async { StatusCode::OK }))
        .route("/v1/sys/health", get(|| async { StatusCode::OK }));
    let state = app_state_with_fake_vault(vault).await;

    assert_eq!(
        health(State(state.clone())).await,
        (StatusCode::OK, "Vault process reachable")
    );
    assert_eq!(ready(State(state)).await, StatusCode::OK);
}

#[tokio::test]
async fn reports_an_unreachable_vault_as_unavailable() {
    let state = app_state_with_unreachable_vault().await;

    assert_eq!(
        health(State(state.clone())).await,
        (StatusCode::SERVICE_UNAVAILABLE, "Vault process unavailable")
    );
    assert_eq!(ready(State(state)).await, StatusCode::SERVICE_UNAVAILABLE);
}
