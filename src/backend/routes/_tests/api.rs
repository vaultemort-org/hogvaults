use axum::{
    Json, Router,
    body::to_bytes,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode},
    response::Response,
    routing::post,
};
use serde_json::{Value, json};

use super::super::api::{TokenUsageRequest, token_usage};
use crate::repositories::_tests::fake_vault::{
    app_state_with_fake_vault, app_state_with_unreachable_vault,
};

fn request(accessors: &[&str]) -> Json<TokenUsageRequest> {
    Json(serde_json::from_value(json!({ "accessors": accessors })).unwrap())
}

fn token_headers() -> HeaderMap {
    HeaderMap::from_iter([(
        "x-vault-token".parse().unwrap(),
        HeaderValue::from_static("token"),
    )])
}

async fn json_body(response: Response) -> Value {
    serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap()
}

#[tokio::test]
async fn returns_token_usage_as_json() {
    let vault = Router::new()
        .route(
            "/v1/sys/capabilities-self",
            post(|| async { Json(json!({ "auth/token/accessors": ["root"] })) }),
        )
        .route(
            "/v1/sys/audit-hash/file",
            post(|| async { Json(json!({ "data": { "hash": "hmac-accessor" } })) }),
        );
    let state = app_state_with_fake_vault(vault).await;
    std::fs::write(&state.audit_path, "").unwrap();

    let response = token_usage(State(state.clone()), token_headers(), request(&["accessor"])).await;
    std::fs::remove_file(&state.audit_path).unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json_body(response).await["tokens"]["accessor"]["events"], json!([]));
}

#[tokio::test]
async fn rejects_a_missing_token_as_unauthorized() {
    let state = app_state_with_unreachable_vault().await;

    let response = token_usage(State(state), HeaderMap::new(), request(&["accessor"])).await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        json_body(response).await,
        json!({ "errors": ["Sign in to view token usage"] })
    );
}

#[tokio::test]
async fn rejects_invalid_accessors_as_a_bad_request() {
    let state = app_state_with_unreachable_vault().await;

    let response = token_usage(State(state), token_headers(), request(&[])).await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        json_body(response).await,
        json!({ "errors": ["Provide between 1 and 100 valid token accessors"] })
    );
}

#[tokio::test]
async fn rejects_tokens_without_token_list_permissions_as_forbidden() {
    let vault = Router::new().route(
        "/v1/sys/capabilities-self",
        post(|| async { Json(json!({ "auth/token/accessors": ["read"] })) }),
    );
    let state = app_state_with_fake_vault(vault).await;

    let response = token_usage(State(state), token_headers(), request(&["accessor"])).await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        json_body(response).await,
        json!({ "errors": ["Token usage requires token-list administrator permissions"] })
    );
}

#[tokio::test]
async fn rejects_a_concurrent_audit_query_as_too_many_requests() {
    let vault = Router::new().route(
        "/v1/sys/capabilities-self",
        post(|| async { Json(json!({ "auth/token/accessors": ["root"] })) }),
    );
    let state = app_state_with_fake_vault(vault).await;
    let _running_query = state.audit_jobs.clone().try_acquire_owned().unwrap();

    let response = token_usage(State(state.clone()), token_headers(), request(&["accessor"])).await;

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        json_body(response).await,
        json!({ "errors": ["Another audit query is running"] })
    );
}

#[tokio::test]
async fn returns_usecase_failures_with_their_status() {
    let state = app_state_with_unreachable_vault().await;

    let response = token_usage(State(state), token_headers(), request(&["accessor"])).await;

    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    assert_eq!(
        json_body(response).await,
        json!({ "errors": ["Vault could not be reached"] })
    );
}
