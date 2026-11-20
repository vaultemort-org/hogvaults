use axum::{
    Json, Router,
    http::StatusCode,
    response::IntoResponse,
    routing::post,
};
use serde_json::{Value, json};

use super::super::{ParamError, RawParams, UsecaseResult, get_token_usage_usecase};
use crate::repositories::_tests::fake_vault::{
    app_state_with_fake_vault, app_state_with_unreachable_vault,
};

fn fake_vault(token_list_capabilities: &'static [&'static str]) -> Router {
    Router::new()
        .route(
            "/v1/sys/capabilities-self",
            post(move || async move {
                Json(json!({ "auth/token/accessors": token_list_capabilities }))
            }),
        )
        .route(
            "/v1/sys/audit-hash/file",
            post(|Json(body): Json<Value>| async move {
                let hash = format!("hmac-{}", body["input"].as_str().unwrap());
                Json(json!({ "data": { "hash": hash } }))
            }),
        )
}

fn raw_params() -> RawParams {
    RawParams {
        token: Some("admin-token".into()),
        accessors: vec!["accessor".into()],
    }
}

fn failure_status(result: UsecaseResult) -> StatusCode {
    match result {
        UsecaseResult::Failure(error) => error.into_response().status(),
        _ => panic!("expected a failure"),
    }
}

#[tokio::test]
async fn reports_usage_of_the_requested_accessors() {
    let state = app_state_with_fake_vault(fake_vault(&["list", "sudo"])).await;
    let record = json!({"type":"response","time":"2026-01-01T00:00:00Z","request":{"client_token_accessor":"hmac-accessor","operation":"read","path":"apps/data/test"}});
    std::fs::write(&state.audit_path, record.to_string()).unwrap();

    let result = get_token_usage_usecase(&state, raw_params()).await;
    std::fs::remove_file(&state.audit_path).unwrap();

    let UsecaseResult::Success(usage) = result else {
        panic!("expected success");
    };
    assert_eq!(usage.tokens["accessor"].events.len(), 1);
}

#[tokio::test]
async fn rejects_invalid_params_before_contacting_vault() {
    let state = app_state_with_unreachable_vault().await;
    let raw_params = RawParams {
        token: None,
        ..raw_params()
    };

    let result = get_token_usage_usecase(&state, raw_params).await;

    assert!(matches!(
        result,
        UsecaseResult::InvalidParams(ParamError::MissingToken)
    ));
}

#[tokio::test]
async fn rejects_tokens_without_token_list_permissions() {
    let state = app_state_with_fake_vault(fake_vault(&["list"])).await;

    let result = get_token_usage_usecase(&state, raw_params()).await;

    assert!(matches!(
        result,
        UsecaseResult::InvalidParams(ParamError::NotTokenListAdministrator)
    ));
}

#[tokio::test]
async fn releases_the_audit_query_slot_after_scanning() {
    let state = app_state_with_fake_vault(fake_vault(&["root"])).await;
    std::fs::write(&state.audit_path, "").unwrap();

    get_token_usage_usecase(&state, raw_params()).await;
    std::fs::remove_file(&state.audit_path).unwrap();

    assert_eq!(state.audit_jobs.available_permits(), 1);
}

#[tokio::test]
async fn fails_when_the_audit_log_is_missing() {
    let state = app_state_with_fake_vault(fake_vault(&["root"])).await;

    let result = get_token_usage_usecase(&state, raw_params()).await;

    assert_eq!(failure_status(result), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn fails_when_vault_is_unreachable() {
    let state = app_state_with_unreachable_vault().await;

    let result = get_token_usage_usecase(&state, raw_params()).await;

    assert_eq!(failure_status(result), StatusCode::BAD_GATEWAY);
}
