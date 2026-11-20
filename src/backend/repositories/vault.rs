use axum::http::StatusCode;
use serde_json::{Value, json};
use std::time::Duration;

use crate::{AppState, utils::api_error::ApiError};

pub(crate) async fn responds_successfully(state: &AppState, path: &str) -> bool {
    let response = state
        .client
        .get(format!("{}{path}", state.vault_address))
        .timeout(Duration::from_secs(2))
        .send()
        .await;

    response.is_ok_and(|response| response.status().is_success())
}

pub(crate) async fn can_list_token_accessors(
    state: &AppState,
    token: &str,
) -> Result<bool, ApiError> {
    let capabilities = post_audit_request(
        state,
        token,
        "sys/capabilities-self",
        json!({ "paths": ["auth/token/accessors"] }),
    )
    .await?;

    let granted_capabilities = capabilities
        .get("auth/token/accessors")
        .or_else(|| capabilities.get("capabilities"))
        .or_else(|| capabilities.pointer("/data/auth/token/accessors"))
        .and_then(Value::as_array);

    let Some(granted_capabilities) = granted_capabilities else {
        return Ok(false);
    };

    let has_root = granted_capabilities.contains(&json!("root"));
    let has_list = granted_capabilities.contains(&json!("list"));
    let has_sudo = granted_capabilities.contains(&json!("sudo"));

    Ok(has_root || (has_list && has_sudo))
}

pub(crate) async fn get_audit_hash(
    state: &AppState,
    token: &str,
    input: &str,
) -> Result<String, ApiError> {
    let response = post_audit_request(
        state,
        token,
        "sys/audit-hash/file",
        json!({ "input": input }),
    )
    .await?;

    response
        .pointer("/data/hash")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "Vault returned no audit hash"))
}

async fn post_audit_request(
    state: &AppState,
    token: &str,
    path: &str,
    body: Value,
) -> Result<Value, ApiError> {
    let response = state
        .client
        .post(format!("{}/v1/{path}", state.vault_address))
        .header("X-Vault-Token", token)
        .json(&body)
        .send()
        .await
        .map_err(|_| ApiError::new(StatusCode::BAD_GATEWAY, "Vault could not be reached"))?;

    let status = response.status();

    if status == StatusCode::FORBIDDEN || status == StatusCode::UNAUTHORIZED {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "Token usage requires administrator audit permissions",
        ));
    }

    if !status.is_success() {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "Vault audit device 'file' is unavailable",
        ));
    }

    response
        .json()
        .await
        .map_err(|_| ApiError::new(StatusCode::BAD_GATEWAY, "Invalid response from Vault"))
}
