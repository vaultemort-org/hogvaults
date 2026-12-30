use super::*;

const FLY_GRAPHQL_URL: &str = "https://api.fly.io/graphql";
const DEFAULT_EXPIRY_HOURS: u64 = 24 * 365 * 20;
const MAX_ERROR_BODY_CHARS: usize = 500;

pub const fn provider() -> RotationProvider {
    RotationProvider {
        id: "fly",
        validate_issue: validate_issue_request,
        issue: issue_from_json,
        validate_revoke: validate_revoke_request,
        revoke: revoke_from_json,
    }
}

pub async fn create_deploy_token(
    send: &ExternalHttpSender,
    params: &DeployTokenParams,
) -> Result<IssuedToken, WasmError> {
    let app_info = lookup_app_info(send, &params.credential, &params.app).await?;

    let hours = params.expiry_hours.unwrap_or(DEFAULT_EXPIRY_HOURS);
    let query = "mutation CreateLimitedAccessToken($name: String!, $organizationId: ID!, $profile: String!, $profileParams: JSON, $expiry: String!) { createLimitedAccessToken(input: { name: $name, organizationId: $organizationId, profile: $profile, profileParams: $profileParams, expiry: $expiry }) { limitedAccessToken { id tokenHeader } } }";
    let variables = json!({
        "name": params.name,
        "organizationId": app_info.organization_id,
        "profile": "deploy",
        "profileParams": {
            "app_id": app_info.id,
        },
        "expiry": format!("{hours}h"),
    });

    let data: CreateTokenData = graphql_request(send, &params.credential, query, variables).await?;

    let Some(token) = data
        .create_limited_access_token
        .and_then(|payload| payload.limited_access_token)
    else {
        return Err(WasmError::Provider(
            "Fly.io did not return a created deploy token.".to_owned(),
        ));
    };

    Ok(IssuedToken {
        secret_value: token.token_header,
        external_id: token.id,
    })
}

pub async fn revoke_token(
    send: &ExternalHttpSender,
    params: &RevokeTokenParams,
) -> Result<(), WasmError> {
    let query = "mutation DeleteLimitedAccessToken($input: DeleteLimitedAccessTokenInput!) { deleteLimitedAccessToken(input: $input) { token } }";
    let variables = json!({
        "input": {
            "id": params.external_id,
        },
    });

    match graphql_request::<Value>(send, &params.credential, query, variables).await {
        Ok(_) => Ok(()),
        Err(WasmError::Provider(message)) if is_token_not_found_error(&message) => Ok(()),
        Err(error) => Err(error),
    }
}

// support
fn validate_issue_request(request_json: &str) -> Result<(), WasmError> {
    let request: DeployTokenParams = serde_json::from_str(request_json)
        .map_err(|error| WasmError::BadRequest(format!("Invalid Fly issue request: {error}")))?;

    validation::require_non_blank(&request.credential, "Fly.io maintenance token is required.")?;
    validation::require_non_blank(&request.app, "Fly.io app name is required.")?;
    validation::require_non_blank(&request.name, "Token name is required.")?;

    if request.expiry_hours == Some(0) {
        return Err(WasmError::BadRequest(
            "Expiry hours must be greater than zero.".to_owned(),
        ));
    }

    Ok(())
}

fn validate_revoke_request(request_json: &str) -> Result<(), WasmError> {
    let request: RevokeTokenParams = serde_json::from_str(request_json)
        .map_err(|error| WasmError::BadRequest(format!("Invalid Fly revoke request: {error}")))?;

    validation::require_non_blank(&request.credential, "Fly.io maintenance token is required.")?;
    validation::require_non_blank(&request.external_id, "Token ID to revoke is required.")?;

    Ok(())
}

fn issue_from_json<'a>(send: &'a ExternalHttpSender, request_json: &'a str) -> IssueFuture<'a> {
    Box::pin(async move {
        let params: DeployTokenParams = serde_json::from_str(request_json).map_err(|error| {
            WasmError::internal(format!(
                "failed to decode validated Fly issue request: {error}"
            ))
        })?;

        let issued = create_deploy_token(send, &params).await?;
        Ok(issued)
    })
}

fn revoke_from_json<'a>(send: &'a ExternalHttpSender, request_json: &'a str) -> RevokeFuture<'a> {
    Box::pin(async move {
        let params: RevokeTokenParams = serde_json::from_str(request_json).map_err(|error| {
            WasmError::internal(format!(
                "failed to decode validated Fly revoke request: {error}"
            ))
        })?;

        revoke_token(send, &params).await?;
        Ok(())
    })
}

async fn lookup_app_info(
    send: &ExternalHttpSender,
    credential: &str,
    app: &str,
) -> Result<AppInfo, WasmError> {
    let query =
        "query AppOrganization($name: String!) { app(name: $name) { id organization { id } } }";
    let variables = json!({ "name": app });
    let data: AppOrganizationData = graphql_request(send, credential, query, variables).await?;

    let Some(app_record) = data.app else {
        return Err(WasmError::Provider(format!(
            "Fly.io app '{app}' was not found or is not accessible with this token."
        )));
    };

    let Some(organization) = app_record.organization else {
        return Err(WasmError::Provider(format!(
            "Fly.io app '{app}' has no accessible organization."
        )));
    };

    Ok(AppInfo {
        id: app_record.id,
        organization_id: organization.id,
    })
}

async fn graphql_request<T: for<'de> Deserialize<'de>>(
    send: &ExternalHttpSender,
    credential: &str,
    query: &str,
    variables: Value,
) -> Result<T, WasmError> {
    let mut headers = BTreeMap::new();
    headers.insert("Authorization".to_owned(), authorization_header(credential));
    headers.insert("Content-Type".to_owned(), "application/json".to_owned());

    let body = serde_json::to_string(&json!({
        "query": query,
        "variables": variables,
    }))
    .map_err(|error| WasmError::internal(format!("failed to serialize Fly request: {error}")))?;

    let response = send(ExternalHttpRequest {
        method: "POST".to_owned(),
        url: FLY_GRAPHQL_URL.to_owned(),
        headers,
        body,
    })
    .await?;

    if !(200..300).contains(&response.status) {
        let excerpt = truncate_excerpt(&response.body, MAX_ERROR_BODY_CHARS);
        return Err(WasmError::Provider(format!(
            "Fly.io API returned HTTP {}: {}",
            response.status, excerpt
        )));
    }

    let parsed: GraphQlResponse<T> = serde_json::from_str(&response.body)
        .map_err(|error| WasmError::Provider(format!("Invalid Fly.io API response: {error}")))?;

    if !parsed.errors.is_empty() {
        let mut messages = Vec::new();
        for error in parsed.errors {
            messages.push(error.message);
        }

        let summary = truncate_excerpt(&messages.join("; "), MAX_ERROR_BODY_CHARS);
        return Err(WasmError::Provider(format!("Fly.io API error: {summary}")));
    }

    let Some(data) = parsed.data else {
        return Err(WasmError::Provider(
            "Fly.io API returned empty data.".to_owned(),
        ));
    };

    Ok(data)
}

fn truncate_excerpt(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    let mut chars = trimmed.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        return format!("{prefix}...");
    }

    prefix
}

fn authorization_header(credential: &str) -> String {
    if credential.starts_with("FlyV1 ") {
        return credential.to_owned();
    }

    if credential.starts_with("fm1") || credential.starts_with("fm2") {
        return format!("FlyV1 {credential}");
    }

    format!("Bearer {credential}")
}

fn is_token_not_found_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    if !lower.starts_with("fly.io api error:") {
        return false;
    }

    lower.contains("token")
        && (lower.contains("not found")
            || lower.contains("already deleted")
            || lower.contains("does not exist"))
}
