use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use serde_json::Value;

use crate::{UiState, routes::api::TokenUsageRequest, utils::api_error::ApiError};

pub(crate) async fn action(
    State(state): State<UiState>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    let (upstream_method, upstream_path, requires_token) = resolve_vault_action(&method, &uri)
        .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, "Invalid Vault action"))?;
    reject_namespaces(&headers)?;
    let mut token = None;
    if requires_token {
        token = Some(read_vault_token(&headers)?);
    }

    if !body.is_empty() {
        let json: Value = serde_json::from_slice(&body)
            .map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "Expected a JSON object"))?;

        if !json.is_object() {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "Expected a JSON object",
            ));
        }
    }

    forward_request(
        &state,
        &state.vault_address,
        upstream_method,
        &upstream_path,
        token,
        body,
    )
    .await
}

pub(crate) async fn token_usage(
    State(state): State<UiState>,
    headers: HeaderMap,
    Json(request): Json<TokenUsageRequest>,
) -> Result<Response, ApiError> {
    let token = read_vault_token(&headers)?;
    let body = serde_json::to_vec(&request).expect("token usage request is serializable");

    forward_request(
        &state,
        &state.vault_audit_address,
        Method::POST,
        "/api/token-usage",
        Some(token),
        body.into(),
    )
    .await
}

fn resolve_vault_action(method: &Method, uri: &Uri) -> Option<(Method, String, bool)> {
    if uri.query().is_some() {
        return None;
    }
    let action_path = uri.path().strip_prefix("/api/vault/")?;
    let (action, name) = action_path.split_once('/').unwrap_or((action_path, ""));

    let valid_name = is_valid_name(name);
    let (upstream_method, path, requires_token) = match (method, action, name) {
        (&Method::GET, "status", "") => (Method::GET, "/v1/sys/seal-status".into(), false),
        (&Method::GET, "apps", "") => (Method::GET, "/v1/apps/metadata?list=true".into(), true),
        (&Method::GET, "secrets", _) if valid_name => {
            (Method::GET, format!("/v1/apps/data/{name}"), true)
        }
        (&Method::GET, "metadata", _) if valid_name => {
            (Method::GET, format!("/v1/apps/metadata/{name}"), true)
        }
        (&Method::POST, "login", _) if valid_name => (
            Method::POST,
            format!("/v1/auth/userpass/login/{name}"),
            false,
        ),
        (&Method::GET, "session", "") => (Method::GET, "/v1/auth/token/lookup-self".into(), true),
        (&Method::DELETE, "session", "") => {
            (Method::POST, "/v1/auth/token/revoke-self".into(), true)
        }
        _ => return None,
    };

    Some((upstream_method, path, requires_token))
}

pub(crate) fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-.@".contains(&byte))
}

pub(crate) struct UserVault<'a> {
    state: &'a UiState,
    token: &'a str,
}

impl<'a> UserVault<'a> {
    pub(crate) fn from_headers(
        state: &'a UiState,
        headers: &'a HeaderMap,
    ) -> Result<Self, ApiError> {
        let token = read_vault_token(headers)?;

        Ok(Self { state, token })
    }

    pub(crate) async fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, ApiError> {
        let unavailable = || ApiError::new(StatusCode::BAD_GATEWAY, "Vault could not be reached");
        let mut request = self
            .state
            .client
            .request(method, format!("{}/v1/{path}", self.state.vault_address))
            .header("X-Vault-Token", self.token);

        if let Some(body) = body {
            request = request.json(&body);
        }

        let response = request.send().await.map_err(|_| unavailable())?;
        let status = response.status();

        if status.is_redirection() {
            return Err(unavailable());
        }

        let body: Value = response.json().await.unwrap_or_default();

        if !status.is_success() {
            let errors = body["errors"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();

            return Err(ApiError { status, errors });
        }

        Ok(body)
    }
}

fn reject_namespaces(headers: &HeaderMap) -> Result<(), ApiError> {
    if headers.contains_key("X-Vault-Namespace") {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "Vault namespaces are not supported",
        ));
    }

    Ok(())
}

fn read_vault_token(headers: &HeaderMap) -> Result<&str, ApiError> {
    reject_namespaces(headers)?;

    headers
        .get("X-Vault-Token")
        .and_then(|value| value.to_str().ok())
        .filter(|token| !token.trim().is_empty())
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "Sign in to continue"))
}

async fn forward_request(
    state: &UiState,
    address: &str,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: Bytes,
) -> Result<Response, ApiError> {
    let unavailable = || ApiError::new(StatusCode::BAD_GATEWAY, "Vault could not be reached");
    let mut request = state.client.request(method, format!("{address}{path}"));

    if let Some(token) = token {
        request = request.header("X-Vault-Token", token);
    }

    if !body.is_empty() {
        request = request
            .header(header::CONTENT_TYPE, "application/json")
            .body(body);
    }

    let response = request.send().await.map_err(|_| unavailable())?;
    let status = response.status();

    if status.is_redirection() {
        return Err(unavailable());
    }

    let content_type = response.headers().get(header::CONTENT_TYPE).cloned();
    let body = response.bytes().await.map_err(|_| unavailable())?;
    let mut response = (status, body).into_response();

    if let Some(content_type) = content_type {
        response
            .headers_mut()
            .insert(header::CONTENT_TYPE, content_type);
    }

    Ok(response)
}
