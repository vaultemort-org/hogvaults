use axum::{Router, http::StatusCode, routing::get};

use super::super::{UsecaseResult, get_readiness_usecase};
use crate::repositories::_tests::fake_vault::{
    app_state_with_fake_vault, app_state_with_unreachable_vault,
};

fn is_ready(result: UsecaseResult) -> bool {
    let UsecaseResult::Success(payload) = result;
    payload.is_ready
}

#[tokio::test]
async fn reports_vault_ready_when_it_reports_healthy() {
    let vault = Router::new().route("/v1/sys/health", get(|| async { StatusCode::OK }));
    let state = app_state_with_fake_vault(vault).await;

    assert!(is_ready(get_readiness_usecase(&state).await));
}

#[tokio::test]
async fn reports_vault_not_ready_when_it_is_sealed() {
    let vault = Router::new().route(
        "/v1/sys/health",
        get(|| async { StatusCode::SERVICE_UNAVAILABLE }),
    );
    let state = app_state_with_fake_vault(vault).await;

    assert!(!is_ready(get_readiness_usecase(&state).await));
}

#[tokio::test]
async fn reports_vault_not_ready_when_it_does_not_respond() {
    let state = app_state_with_unreachable_vault().await;

    assert!(!is_ready(get_readiness_usecase(&state).await));
}
