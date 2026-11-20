use axum::{Json, Router, http::StatusCode, response::IntoResponse, routing::post};
use serde_json::json;

use super::super::validator::{ParamError, RawParams, parse_params};
use crate::{
    AppState,
    repositories::_tests::fake_vault::{
        app_state_with_fake_vault, app_state_with_unreachable_vault,
    },
};

async fn vault_granting(token_list_capabilities: &'static [&'static str]) -> AppState {
    let vault = Router::new().route(
        "/v1/sys/capabilities-self",
        post(move || async move {
            Json(json!({ "auth/token/accessors": token_list_capabilities }))
        }),
    );

    app_state_with_fake_vault(vault).await
}

fn raw_params(token: Option<&str>, accessors: &[&str]) -> RawParams {
    RawParams {
        token: token.map(str::to_owned),
        accessors: accessors.iter().map(|accessor| accessor.to_string()).collect(),
    }
}

async fn param_error(state: &AppState, raw_params: RawParams) -> ParamError {
    match parse_params(state, raw_params).await {
        Ok(Err(param_error)) => param_error,
        _ => panic!("expected invalid params"),
    }
}

#[tokio::test]
async fn accepts_a_token_list_administrator_with_valid_accessors() {
    let state = vault_granting(&["list", "sudo"]).await;

    let raw_params = raw_params(Some("token"), &["accessor-1", "accessor_2"]);

    let Ok(Ok(params)) = parse_params(&state, raw_params).await else {
        panic!("expected valid params");
    };

    assert_eq!(params.token, "token");
    assert_eq!(params.accessors, ["accessor-1", "accessor_2"]);
}

#[tokio::test]
async fn accepts_root_tokens_and_the_largest_allowed_accessor_list() {
    let state = vault_granting(&["root"]).await;
    let longest = "a".repeat(128);
    let accessors = vec![longest.as_str(); 100];

    assert!(matches!(
        parse_params(&state, raw_params(Some("token"), &accessors)).await,
        Ok(Ok(_))
    ));
}

#[tokio::test]
async fn rejects_a_missing_or_empty_token_before_contacting_vault() {
    let state = app_state_with_unreachable_vault().await;

    for token in [None, Some("")] {
        assert_eq!(
            param_error(&state, raw_params(token, &[])).await,
            ParamError::MissingToken
        );
    }
}

#[tokio::test]
async fn rejects_invalid_accessor_lists_before_contacting_vault() {
    let state = app_state_with_unreachable_vault().await;
    let too_long = "a".repeat(129);
    let too_many = vec!["accessor"; 101];
    let invalid_lists: [&[&str]; 5] = [
        &[],
        &too_many,
        &[""],
        &[&too_long],
        &["accessor/../sys"],
    ];

    for accessors in invalid_lists {
        assert_eq!(
            param_error(&state, raw_params(Some("token"), accessors)).await,
            ParamError::InvalidAccessors
        );
    }
}

#[tokio::test]
async fn rejects_tokens_without_token_list_permissions() {
    let state = vault_granting(&["list"]).await;

    assert_eq!(
        param_error(&state, raw_params(Some("token"), &["accessor"])).await,
        ParamError::NotTokenListAdministrator
    );
}

#[tokio::test]
async fn rejects_a_second_audit_query_while_one_is_running() {
    let state = vault_granting(&["root"]).await;
    let _running_query = state.audit_jobs.clone().try_acquire_owned().unwrap();

    assert_eq!(
        param_error(&state, raw_params(Some("token"), &["accessor"])).await,
        ParamError::AuditQueryRunning
    );
}

#[tokio::test]
async fn fails_when_vault_cannot_check_permissions() {
    let state = app_state_with_unreachable_vault().await;

    let Err(error) = parse_params(&state, raw_params(Some("token"), &["accessor"])).await else {
        panic!("expected a failure");
    };

    assert_eq!(error.into_response().status(), StatusCode::BAD_GATEWAY);
}
