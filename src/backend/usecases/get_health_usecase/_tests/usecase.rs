use axum::{Router, http::StatusCode, routing::get};

use super::super::{UsecaseResult, get_health_usecase};
use crate::repositories::_tests::fake_vault::{
    app_state_with_fake_vault, app_state_with_unreachable_vault,
};

fn is_reachable(result: UsecaseResult) -> bool {
    let UsecaseResult::Success(payload) = result;
    payload.is_reachable
}

#[tokio::test]
async fn reports_vault_reachable_when_it_returns_its_seal_status() {
    let vault = Router::new().route("/v1/sys/seal-status", get(|| async { StatusCode::OK }));
    let state = app_state_with_fake_vault(vault).await;

    assert!(is_reachable(get_health_usecase(&state).await));
}

#[tokio::test]
async fn reports_vault_unreachable_when_it_rejects_the_seal_status_request() {
    let vault = Router::new().route(
        "/v1/sys/seal-status",
        get(|| async { StatusCode::INTERNAL_SERVER_ERROR }),
    );
    let state = app_state_with_fake_vault(vault).await;

    assert!(!is_reachable(get_health_usecase(&state).await));
}

#[tokio::test]
async fn reports_vault_unreachable_when_it_does_not_respond() {
    let state = app_state_with_unreachable_vault().await;

    assert!(!is_reachable(get_health_usecase(&state).await));
}
