mod main;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::utils::{
    external_http::{ExternalHttpRequest, ExternalHttpSender},
    wasm_error::WasmError,
};

pub use main::{create_deploy_token, revoke_token};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct DeployTokenParams {
    pub credential: String,
    pub app: String,
    pub name: String,
    #[serde(default)]
    pub expiry_hours: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct RevokeTokenParams {
    pub credential: String,
    pub external_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuedToken {
    pub secret_value: String,
    pub external_id: String,
}

#[derive(Deserialize)]
struct GraphQlResponse<T> {
    data: Option<T>,
    #[serde(default)]
    errors: Vec<GraphQlError>,
}

#[derive(Deserialize)]
struct GraphQlError {
    message: String,
}

#[derive(Deserialize)]
struct AppOrganizationData {
    app: Option<AppRecord>,
}

#[derive(Deserialize)]
struct AppRecord {
    id: String,
    organization: Option<OrganizationRecord>,
}

#[derive(Deserialize)]
struct OrganizationRecord {
    id: String,
}

struct AppInfo {
    id: String,
    organization_id: String,
}

#[derive(Deserialize)]
struct CreateTokenData {
    #[serde(rename = "createLimitedAccessToken")]
    create_limited_access_token: Option<CreateTokenPayload>,
}

#[derive(Deserialize)]
struct CreateTokenPayload {
    #[serde(rename = "limitedAccessToken")]
    limited_access_token: Option<LimitedAccessToken>,
}

#[derive(Deserialize)]
struct LimitedAccessToken {
    id: String,
    #[serde(rename = "tokenHeader")]
    token_header: String,
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::utils::{external_http::ExternalHttpResponse, test_support::mock_http_sender};

    mod create_deploy_token;
    mod revoke_token;
}
