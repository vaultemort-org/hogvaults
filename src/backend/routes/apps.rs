use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::{
    UiState,
    routes::vault_actions::{UserVault, invalid_vault_response, is_valid_name, read_policies},
    utils::api_error::ApiError,
};

#[derive(Deserialize)]
pub(crate) struct AppNameRequest {
    name: String,
}

pub(crate) async fn list_apps(
    State(state): State<UiState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let vault = UserVault::from_headers(&state, &headers)?;
    let apps = list_app_ids(&vault).await?;

    Ok(Json(json!({ "apps": apps })))
}

pub(crate) async fn create_app(
    State(state): State<UiState>,
    headers: HeaderMap,
    Json(request): Json<AppNameRequest>,
) -> Result<Json<Value>, ApiError> {
    let vault = UserVault::from_headers(&state, &headers)?;
    let name = validate_app_name(&request.name)?;

    if find_app_with_name(&vault, name).await?.is_some() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "An app with this name already exists.",
        ));
    }

    let id = Uuid::new_v4().to_string();
    vault
        .request(
            Method::POST,
            &format!("apps/data/{id}"),
            Some(json!({ "data": {}, "options": { "cas": 0 } })),
        )
        .await?;
    vault
        .request(
            Method::POST,
            &format!("apps/metadata/{id}"),
            Some(json!({ "custom_metadata": { "vaultemort_name": name } })),
        )
        .await?;

    Ok(Json(json!({ "id": id })))
}

pub(crate) async fn rename_app(
    State(state): State<UiState>,
    Path(app): Path<String>,
    headers: HeaderMap,
    Json(request): Json<AppNameRequest>,
) -> Result<StatusCode, ApiError> {
    let vault = UserVault::from_headers(&state, &headers)?;

    if !is_valid_name(&app) {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "Invalid app"));
    }

    let name = validate_app_name(&request.name)?;

    if let Some(path) = find_app_with_name(&vault, name).await?
        && path != app
    {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "An app with this name already exists.",
        ));
    }

    let mut custom_metadata = read_custom_metadata(&vault, &app).await?;
    custom_metadata.insert("vaultemort_name".into(), json!(name));

    vault
        .request(
            Method::POST,
            &format!("apps/metadata/{app}"),
            Some(json!({ "custom_metadata": custom_metadata })),
        )
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(crate) struct SaveSecretsRequest {
    version: u64,
    secrets: Vec<SecretField>,
}

#[derive(Deserialize)]
struct SecretField {
    name: String,
    value: String,
}

pub(crate) async fn save_secrets(
    State(state): State<UiState>,
    Path(app): Path<String>,
    headers: HeaderMap,
    Json(request): Json<SaveSecretsRequest>,
) -> Result<Json<Value>, ApiError> {
    let vault = UserVault::from_headers(&state, &headers)?;

    if !is_valid_name(&app) {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "Invalid app"));
    }

    if request.version == 0 {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "Reload the app before saving.",
        ));
    }

    let mut secrets = Map::new();
    for field in request.secrets {
        if field.name.trim().is_empty() {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "Every secret needs a name.",
            ));
        }

        if secrets.contains_key(&field.name) {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                format!("Duplicate secret name: {}", field.name),
            ));
        }

        secrets.insert(field.name, Value::String(field.value));
    }

    let response = vault
        .request(
            Method::POST,
            &format!("apps/data/{app}"),
            Some(json!({ "data": secrets, "options": { "cas": request.version } })),
        )
        .await?;
    let Some(version) = response["data"]["version"].as_u64() else {
        return Err(invalid_vault_response());
    };

    Ok(Json(json!({ "version": version })))
}

#[derive(Deserialize)]
pub(crate) struct CreateTokenRequest {
    name: String,
    expiry: String,
}

pub(crate) async fn create_token(
    State(state): State<UiState>,
    Path(app): Path<String>,
    headers: HeaderMap,
    Json(request): Json<CreateTokenRequest>,
) -> Result<Json<Value>, ApiError> {
    let vault = UserVault::from_headers(&state, &headers)?;

    if !is_valid_app_id(&app) {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "Invalid app"));
    }

    let mut display_name = request.name.trim();
    if display_name.is_empty() {
        display_name = &app;
    }

    if display_name.chars().count() > 128 {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "Token names can have at most 128 characters",
        ));
    }

    let policy_name = format!("vaultemort-app-{app}");
    let mut options = json!({
        "display_name": display_name,
        "policies": [policy_name],
        "no_default_policy": true,
        "no_parent": true,
        "meta": { "vaultemort_app": app },
    });

    match request.expiry.as_str() {
        "periodic" => {
            options["period"] = json!("24h");
            options["renewable"] = json!(true);
        }
        "1" | "24" | "168" | "720" => {
            let ttl = format!("{}h", request.expiry);
            options["ttl"] = json!(ttl);
            options["explicit_max_ttl"] = json!(ttl);
            options["renewable"] = json!(false);
        }
        _ => {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "Choose a supported token lifetime",
            ));
        }
    }

    let policy = format!(
        r#"path "apps/data/{app}" {{
  capabilities = ["read"]
}}
path "auth/token/lookup-self" {{
  capabilities = ["read"]
}}
path "auth/token/renew-self" {{
  capabilities = ["update"]
}}
"#
    );
    vault
        .request(
            Method::PUT,
            &format!("sys/policies/acl/{policy_name}"),
            Some(json!({ "policy": policy })),
        )
        .await?;

    let response = vault
        .request(Method::POST, "auth/token/create", Some(options))
        .await?;
    let (Some(token), Some(lease_duration)) = (
        response["auth"]["client_token"].as_str(),
        response["auth"]["lease_duration"].as_u64(),
    ) else {
        return Err(invalid_vault_response());
    };

    Ok(Json(json!({
        "token": token,
        "lease_duration": lease_duration,
    })))
}

pub(crate) async fn delete_app(
    State(state): State<UiState>,
    Path(app): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let vault = UserVault::from_headers(&state, &headers)?;

    if !is_valid_app_id(&app) {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "Invalid app"));
    }

    let deny_policy = format!(r#"path "apps/data/{app}" {{ capabilities = ["deny"] }}"#);
    vault
        .request(
            Method::PUT,
            &format!("sys/policies/acl/vaultemort-app-{app}"),
            Some(json!({ "policy": deny_policy })),
        )
        .await?;

    for token in find_app_tokens(&vault, &app).await? {
        let revoked = vault
            .request(
                Method::POST,
                "auth/token/revoke-accessor",
                Some(json!({ "accessor": token["accessor"] })),
            )
            .await;

        match revoked {
            Err(error)
                if !matches!(
                    error.status,
                    StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND
                ) =>
            {
                return Err(error);
            }
            _ => {}
        }
    }

    vault
        .request(Method::DELETE, &format!("apps/metadata/{app}"), None)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn list_tokens(
    State(state): State<UiState>,
    Path(app): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let vault = UserVault::from_headers(&state, &headers)?;

    if !is_valid_app_id(&app) {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "Invalid app"));
    }

    let tokens = find_app_tokens(&vault, &app).await?;

    Ok(Json(json!({ "tokens": tokens })))
}

pub(crate) async fn revoke_token(
    State(state): State<UiState>,
    Path((app, accessor)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let vault = UserVault::from_headers(&state, &headers)?;

    if !is_valid_app_id(&app) || !is_valid_name(&accessor) {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "Invalid app token"));
    }

    let lookup = vault
        .request(
            Method::POST,
            "auth/token/lookup-accessor",
            Some(json!({ "accessor": accessor })),
        )
        .await?;

    if !belongs_to_app(&lookup["data"], &app)? {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "Token does not belong to this app.",
        ));
    }

    vault
        .request(
            Method::POST,
            "auth/token/revoke-accessor",
            Some(json!({ "accessor": accessor })),
        )
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

async fn find_app_tokens(vault: &UserVault<'_>, app: &str) -> Result<Vec<Value>, ApiError> {
    let listed = vault
        .request(Method::GET, "auth/token/accessors?list=true", None)
        .await?;
    let Some(accessors) = listed["data"]["keys"].as_array() else {
        return Err(invalid_vault_response());
    };

    let mut tokens = Vec::new();
    for accessor in accessors {
        let Some(accessor) = accessor.as_str().filter(|accessor| is_valid_name(accessor)) else {
            return Err(invalid_vault_response());
        };

        let lookup = vault
            .request(
                Method::POST,
                "auth/token/lookup-accessor",
                Some(json!({ "accessor": accessor })),
            )
            .await;

        let mut token = match lookup {
            Ok(mut lookup) => lookup.get_mut("data").map(Value::take).unwrap_or_default(),
            Err(error)
                if matches!(
                    error.status,
                    StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND
                ) =>
            {
                continue;
            }
            Err(error) => return Err(error),
        };

        if belongs_to_app(&token, app)? {
            token["accessor"] = json!(accessor);
            tokens.push(token);
        }
    }

    Ok(tokens)
}

fn is_valid_app_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 63
        && !id.starts_with(['-', '_'])
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_-".contains(&byte)
        })
}

fn validate_app_name(name: &str) -> Result<&str, ApiError> {
    let name = name.trim();

    if !is_valid_app_id(name) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "Use 1–63 lowercase letters, numbers, hyphens, or underscores.",
        ));
    }

    Ok(name)
}

async fn list_app_ids(vault: &UserVault<'_>) -> Result<Vec<String>, ApiError> {
    let listed = match vault
        .request(Method::GET, "apps/metadata?list=true", None)
        .await
    {
        Ok(listed) => listed,
        Err(error) if error.status == StatusCode::NOT_FOUND => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let Some(keys) = listed["data"]["keys"].as_array() else {
        return Err(invalid_vault_response());
    };

    let mut ids = Vec::new();
    for key in keys {
        let Some(key) = key.as_str() else {
            return Err(invalid_vault_response());
        };

        if is_valid_name(key) {
            ids.push(key.to_owned());
        }
    }

    Ok(ids)
}

async fn read_custom_metadata(
    vault: &UserVault<'_>,
    app: &str,
) -> Result<Map<String, Value>, ApiError> {
    let metadata = vault
        .request(Method::GET, &format!("apps/metadata/{app}"), None)
        .await?;

    match metadata
        .get("data")
        .and_then(|data| data.get("custom_metadata"))
    {
        Some(Value::Object(custom_metadata)) => Ok(custom_metadata.clone()),
        Some(Value::Null) => Ok(Map::new()),
        _ => Err(invalid_vault_response()),
    }
}

async fn find_app_with_name(vault: &UserVault<'_>, name: &str) -> Result<Option<String>, ApiError> {
    for path in list_app_ids(vault).await? {
        let custom_metadata = read_custom_metadata(vault, &path).await?;
        let mut app_name = path.as_str();
        if let Some(custom_name) = custom_metadata
            .get("vaultemort_name")
            .and_then(Value::as_str)
            && !custom_name.is_empty()
        {
            app_name = custom_name;
        }

        if app_name == name {
            return Ok(Some(path));
        }
    }

    Ok(None)
}

fn belongs_to_app(token: &Value, app: &str) -> Result<bool, ApiError> {
    let Some(policies) = read_policies(token) else {
        return Err(invalid_vault_response());
    };

    let token_app = match token.get("meta") {
        Some(Value::Object(meta)) => meta.get("vaultemort_app"),
        Some(Value::Null) => None,
        _ => return Err(invalid_vault_response()),
    };

    if token_app.is_some_and(|app| !app.is_string()) {
        return Err(invalid_vault_response());
    }

    Ok(token_app == Some(&json!(app)) && policies == &[json!(format!("vaultemort-app-{app}"))])
}
