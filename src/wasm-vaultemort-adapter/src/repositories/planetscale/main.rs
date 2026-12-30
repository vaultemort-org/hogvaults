use super::*;

const PLANETSCALE_API_BASE_URL: &str = "https://api.planetscale.com/v1";
const DEFAULT_MYSQL_ROLE: &str = "readwriter";
const DEFAULT_POSTGRES_QUERY: &str = "sslmode=verify-full";
const DEFAULT_MYSQL_QUERY: &str = "sslaccept=strict";
const MAX_ERROR_BODY_CHARS: usize = 500;
const ALLOWED_ENGINES: [&str; 2] = ["postgres", "mysql"];
const ALLOWED_MYSQL_ROLES: [&str; 4] = ["reader", "writer", "readwriter", "admin"];

pub const fn provider() -> RotationProvider {
    RotationProvider {
        id: "planetscale",
        validate_issue: validate_issue_request,
        issue: issue_from_json,
        validate_revoke: validate_revoke_request,
        revoke: revoke_from_json,
    }
}

pub async fn create_credential(
    send: &ExternalHttpSender,
    params: &CreateCredentialParams,
) -> Result<IssuedToken, WasmError> {
    let branch_url = branch_api_url(&params.organization, &params.database, &params.branch);
    let (url, body) = build_create_request(&branch_url, params)?;

    let response = send_json_request(send, "POST", url, &params.credential, body).await?;

    if !(200..300).contains(&response.status) {
        return Err(WasmError::Provider(format_api_error(
            response.status,
            &response.body,
        )));
    }

    if params.engine == "mysql" {
        let created = parse_mysql_credential(&response.body, params)?;
        return Ok(created);
    }

    let created = parse_postgres_credential(&response.body, params)?;
    Ok(created)
}

pub async fn revoke_credential(
    send: &ExternalHttpSender,
    params: &RevokeCredentialParams,
) -> Result<(), WasmError> {
    let branch_url = branch_api_url(&params.organization, &params.database, &params.branch);
    let id_seg = encode_uri_component(&params.external_id);
    let resource = resource_segment(&params.engine);
    let url = format!("{branch_url}/{resource}/{id_seg}");
    let body = build_revoke_body(params)?;

    let response = send_json_request(send, "DELETE", url, &params.credential, body).await?;

    if (200..300).contains(&response.status) {
        return Ok(());
    }

    // Only treat a structured not_found 404 as already revoked when the branch itself exists and is accessible.
    if response.status == 404 && is_not_found_body(&response.body) {
        if branch_exists(send, &branch_url, &params.credential).await {
            return Ok(());
        }

        return Err(WasmError::Provider(format!(
            "PlanetScale credential not found and branch '{}/{}/{}' could not be verified (check target config and branch read permission).",
            params.organization, params.database, params.branch,
        )));
    }

    Err(WasmError::Provider(format_api_error(
        response.status,
        &response.body,
    )))
}

// support
fn validate_issue_request(request_json: &str) -> Result<(), WasmError> {
    let request: CreateCredentialParams = serde_json::from_str(request_json).map_err(|error| {
        WasmError::BadRequest(format!("Invalid PlanetScale issue request: {error}"))
    })?;

    validation::require_non_blank(
        &request.credential,
        "PlanetScale service token is required.",
    )?;
    require_engine(&request.engine)?;
    validation::require_non_blank(
        &request.organization,
        "PlanetScale organization is required.",
    )?;
    validation::require_non_blank(&request.database, "PlanetScale database name is required.")?;
    validation::require_non_blank(&request.branch, "PlanetScale branch name is required.")?;
    validation::require_non_blank(&request.name, "Credential name is required.")?;

    if request.engine == "mysql"
        && let Some(role) = request.role.as_deref()
        && !role.is_empty()
        && !ALLOWED_MYSQL_ROLES.contains(&role)
    {
        return Err(WasmError::BadRequest(
            "PlanetScale MySQL role must be 'reader', 'writer', 'readwriter', or 'admin'."
                .to_owned(),
        ));
    }

    if request.ttl_seconds == Some(0) {
        return Err(WasmError::BadRequest(
            "TTL seconds must be greater than zero.".to_owned(),
        ));
    }

    if let Some(query) = &request.uri_query {
        validation::require_valid_uri_query(query)?;
    }

    Ok(())
}

fn validate_revoke_request(request_json: &str) -> Result<(), WasmError> {
    let request: RevokeCredentialParams = serde_json::from_str(request_json).map_err(|error| {
        WasmError::BadRequest(format!("Invalid PlanetScale revoke request: {error}"))
    })?;

    validation::require_non_blank(
        &request.credential,
        "PlanetScale service token is required.",
    )?;
    require_engine(&request.engine)?;
    validation::require_non_blank(
        &request.organization,
        "PlanetScale organization is required.",
    )?;
    validation::require_non_blank(&request.database, "PlanetScale database name is required.")?;
    validation::require_non_blank(&request.branch, "PlanetScale branch name is required.")?;
    validation::require_non_blank(&request.external_id, "Credential ID to revoke is required.")?;

    Ok(())
}

fn issue_from_json<'a>(send: &'a ExternalHttpSender, request_json: &'a str) -> IssueFuture<'a> {
    Box::pin(async move {
        let params: CreateCredentialParams =
            serde_json::from_str(request_json).map_err(|error| {
                WasmError::internal(format!(
                    "failed to decode validated PlanetScale issue request: {error}"
                ))
            })?;

        let issued = create_credential(send, &params).await?;
        Ok(issued)
    })
}

fn revoke_from_json<'a>(send: &'a ExternalHttpSender, request_json: &'a str) -> RevokeFuture<'a> {
    Box::pin(async move {
        let params: RevokeCredentialParams =
            serde_json::from_str(request_json).map_err(|error| {
                WasmError::internal(format!(
                    "failed to decode validated PlanetScale revoke request: {error}"
                ))
            })?;

        revoke_credential(send, &params).await?;
        Ok(())
    })
}

fn build_create_request(
    branch_url: &str,
    params: &CreateCredentialParams,
) -> Result<(String, String), WasmError> {
    let mut body = Map::new();
    body.insert("name".to_owned(), Value::String(params.name.clone()));

    if let Some(ttl) = params.ttl_seconds {
        body.insert("ttl".to_owned(), json!(ttl));
    }

    if params.engine == "mysql" {
        let mysql_role = params
            .role
            .as_deref()
            .filter(|value| !value.is_empty())
            .unwrap_or(DEFAULT_MYSQL_ROLE);
        body.insert("role".to_owned(), Value::String(mysql_role.to_owned()));
    } else if !params.inherited_roles.is_empty() {
        body.insert("inherited_roles".to_owned(), json!(params.inherited_roles));
    }

    let resource = resource_segment(&params.engine);
    let url = format!("{branch_url}/{resource}");

    let encoded = serde_json::to_string(&Value::Object(body)).map_err(|error| {
        WasmError::internal(format!("failed to serialize PlanetScale request: {error}"))
    })?;

    Ok((url, encoded))
}

fn build_revoke_body(params: &RevokeCredentialParams) -> Result<String, WasmError> {
    if params.engine != "postgres" {
        return Ok(String::new());
    }

    let Some(successor) = params
        .successor
        .as_deref()
        .filter(|value| !value.is_empty())
    else {
        return Ok(String::new());
    };

    let encoded = serde_json::to_string(&json!({ "successor": successor })).map_err(|error| {
        WasmError::internal(format!(
            "failed to serialize PlanetScale revoke body: {error}"
        ))
    })?;

    Ok(encoded)
}

fn parse_postgres_credential(
    body: &str,
    params: &CreateCredentialParams,
) -> Result<IssuedToken, WasmError> {
    let created: PostgresRoleResponse = serde_json::from_str(body).map_err(|error| {
        WasmError::Provider(format!("Invalid PlanetScale API response: {error}"))
    })?;

    if created.password.is_empty() {
        return Err(WasmError::Provider(
            "PlanetScale did not return a plaintext password for the created role.".to_owned(),
        ));
    }

    let secret_value = format_database_uri(
        "postgresql",
        &created.username,
        &created.password,
        &created.access_host_url,
        &created.database_name,
        params.uri_query.as_deref(),
        DEFAULT_POSTGRES_QUERY,
    );

    Ok(IssuedToken {
        secret_value,
        external_id: created.id,
    })
}

fn parse_mysql_credential(
    body: &str,
    params: &CreateCredentialParams,
) -> Result<IssuedToken, WasmError> {
    let created: MysqlPasswordResponse = serde_json::from_str(body).map_err(|error| {
        WasmError::Provider(format!("Invalid PlanetScale API response: {error}"))
    })?;

    if created.plain_text.is_empty() {
        return Err(WasmError::Provider(
            "PlanetScale did not return a plaintext password for the created branch password."
                .to_owned(),
        ));
    }

    let secret_value = format_database_uri(
        "mysql",
        &created.username,
        &created.plain_text,
        &created.access_host_url,
        &params.database,
        params.uri_query.as_deref(),
        DEFAULT_MYSQL_QUERY,
    );

    Ok(IssuedToken {
        secret_value,
        external_id: created.id,
    })
}

async fn send_json_request(
    send: &ExternalHttpSender,
    method: &str,
    url: String,
    credential: &str,
    body: String,
) -> Result<ExternalHttpResponse, WasmError> {
    let mut headers = BTreeMap::new();
    headers.insert("Authorization".to_owned(), authorization_header(credential));

    if !body.is_empty() {
        headers.insert("Content-Type".to_owned(), "application/json".to_owned());
    }

    let response = send(ExternalHttpRequest {
        method: method.to_owned(),
        url,
        headers,
        body,
    })
    .await?;

    Ok(response)
}

async fn branch_exists(send: &ExternalHttpSender, branch_url: &str, credential: &str) -> bool {
    let Ok(response) = send_json_request(
        send,
        "GET",
        branch_url.to_owned(),
        credential,
        String::new(),
    )
    .await
    else {
        return false;
    };

    (200..300).contains(&response.status)
}

fn branch_api_url(organization: &str, database: &str, branch: &str) -> String {
    let org_seg = encode_uri_component(organization);
    let db_seg = encode_uri_component(database);
    let branch_seg = encode_uri_component(branch);

    format!(
        "{PLANETSCALE_API_BASE_URL}/organizations/{org_seg}/databases/{db_seg}/branches/{branch_seg}"
    )
}

fn resource_segment(engine: &str) -> &'static str {
    if engine == "mysql" {
        return "passwords";
    }

    "roles"
}

fn is_not_found_body(body: &str) -> bool {
    let Ok(parsed) = serde_json::from_str::<PlanetscaleErrorBody>(body) else {
        return false;
    };

    parsed.code == "not_found"
}

fn format_api_error(status: u16, body: &str) -> String {
    if let Ok(parsed) = serde_json::from_str::<PlanetscaleErrorBody>(body)
        && !parsed.message.is_empty()
    {
        let excerpt = truncate_excerpt(&parsed.message, MAX_ERROR_BODY_CHARS);
        return format!("PlanetScale API error (HTTP {status}): {excerpt}");
    }

    let excerpt = truncate_excerpt(body, MAX_ERROR_BODY_CHARS);
    format!("PlanetScale API returned HTTP {status}: {excerpt}")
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

// PlanetScale service tokens use raw `<token_id>:<token_secret>` without a Bearer prefix.
fn authorization_header(credential: &str) -> String {
    if credential.contains(':') {
        return credential.to_owned();
    }

    format!("Bearer {credential}")
}

fn format_database_uri(
    scheme: &str,
    username: &str,
    password: &str,
    host: &str,
    database_name: &str,
    custom_query: Option<&str>,
    default_query: &str,
) -> String {
    let user_enc = encode_uri_component(username);
    let pass_enc = encode_uri_component(password);
    let db_enc = encode_uri_component(database_name);

    let mut query = default_query;
    if let Some(value) = custom_query {
        let stripped = value.trim_start_matches('?');
        if !stripped.is_empty() {
            query = stripped;
        }
    }

    format!("{scheme}://{user_enc}:{pass_enc}@{host}/{db_enc}?{query}")
}

fn encode_uri_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        let is_unreserved =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }

    out
}

fn require_engine(engine: &str) -> Result<(), WasmError> {
    if !ALLOWED_ENGINES.contains(&engine) {
        return Err(WasmError::BadRequest(
            "PlanetScale engine must be postgres or mysql.".to_owned(),
        ));
    }

    Ok(())
}
