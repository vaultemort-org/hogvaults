use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    routing::{get, post},
};
use serde_json::{Value, json};
use tokio::sync::Semaphore;

use super::super::vault_actions::{login, session};
use crate::{UiState, repositories::_tests::fake_vault::app_state_with_fake_vault};

type RevokedTokens = Arc<Mutex<Vec<String>>>;

async fn fake_vault(policies: &'static [&'static str]) -> (UiState, RevokedTokens) {
    let revoked_tokens = RevokedTokens::default();
    let revoked = revoked_tokens.clone();
    let vault = Router::new()
        .route(
            "/v1/auth/userpass/login/{name}",
            post(move |headers: HeaderMap| async move {
                assert!(!headers.contains_key("x-vault-token"));
                Json(json!({ "auth": { "client_token": "issued-token", "policies": policies } }))
            }),
        )
        .route(
            "/v1/auth/token/revoke-self",
            post(move |headers: HeaderMap| async move {
                let token = headers["x-vault-token"].to_str().unwrap().to_owned();
                revoked.lock().unwrap().push(token);
                StatusCode::NO_CONTENT
            }),
        )
        .route(
            "/v1/auth/token/lookup-self",
            get(move |headers: HeaderMap| async move {
                assert_eq!(headers["x-vault-token"], "user-token");
                Json(json!({ "data": { "policies": policies } }))
            }),
        );
    let state = app_state_with_fake_vault(vault).await;
    let ui_state = UiState {
        vault_address: state.vault_address,
        vault_audit_address: "http://127.0.0.1:1".into(),
        client: state.client,
        requests: Arc::new(Semaphore::new(16)),
    };

    (ui_state, revoked_tokens)
}

async fn sign_in(state: UiState) -> Result<Json<Value>, StatusCode> {
    let request = Json(serde_json::from_value(json!({ "password": "secret" })).unwrap());

    login(
        State(state),
        Path("admin".into()),
        HeaderMap::new(),
        request,
    )
    .await
    .map_err(|error| error.status)
}

async fn look_up_session(state: UiState) -> Result<Json<Value>, StatusCode> {
    let headers = HeaderMap::from_iter([(
        "x-vault-token".parse().unwrap(),
        HeaderValue::from_static("user-token"),
    )]);

    session(State(state), headers)
        .await
        .map_err(|error| error.status)
}

#[tokio::test]
async fn signs_in_dashboard_administrators() {
    let (state, revoked_tokens) = fake_vault(&["default", "vaultemort-admin"]).await;

    let Json(response) = sign_in(state).await.unwrap();

    assert_eq!(response["auth"]["client_token"], "issued-token");
    assert!(revoked_tokens.lock().unwrap().is_empty());
}

#[tokio::test]
async fn rejects_and_revokes_root_tokens_issued_by_userpass() {
    let (state, revoked_tokens) = fake_vault(&["root"]).await;

    let status = sign_in(state).await.unwrap_err();

    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(*revoked_tokens.lock().unwrap(), ["issued-token"]);
}

#[tokio::test]
async fn accepts_administrator_sessions() {
    let (state, _) = fake_vault(&["vaultemort-admin"]).await;

    assert!(look_up_session(state).await.is_ok());
}

#[tokio::test]
async fn rejects_root_sessions_without_revoking_them() {
    let (state, revoked_tokens) = fake_vault(&["root"]).await;

    let status = look_up_session(state).await.unwrap_err();

    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(revoked_tokens.lock().unwrap().is_empty());
}

#[tokio::test]
async fn rejects_malformed_vault_responses_instead_of_signing_in() {
    let bodies = [
        "not json",
        r#"{ "data": {} }"#,
        r#"{ "auth": { "client_token": "issued-token" } }"#,
        r#"{ "auth": { "client_token": "issued-token", "policies": [null] },
            "data": { "policies": [null] } }"#,
    ];

    for body in bodies {
        let vault = Router::new().fallback(move || async move { body });
        let state = app_state_with_fake_vault(vault).await;
        let state = UiState {
            vault_address: state.vault_address,
            vault_audit_address: "http://127.0.0.1:1".into(),
            client: state.client,
            requests: Arc::new(Semaphore::new(16)),
        };

        assert_eq!(
            sign_in(state.clone()).await.unwrap_err(),
            StatusCode::BAD_GATEWAY
        );
        assert_eq!(
            look_up_session(state).await.unwrap_err(),
            StatusCode::BAD_GATEWAY
        );
    }
}
