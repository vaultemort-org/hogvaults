mod main;

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{
    repositories::rotation_provider::{IssueFuture, IssuedToken, RevokeFuture, RotationProvider},
    utils::{
        external_http::{ExternalHttpRequest, ExternalHttpResponse, ExternalHttpSender},
        validation,
        wasm_error::WasmError,
    },
};

pub use main::provider;

#[cfg(test)]
pub use main::{create_credential, revoke_credential};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct CreateCredentialParams {
    pub credential: String,
    pub engine: String,
    pub organization: String,
    pub database: String,
    pub branch: String,
    pub name: String,
    pub role: Option<String>,
    #[serde(default)]
    pub inherited_roles: Vec<String>,
    pub ttl_seconds: Option<u64>,
    pub uri_query: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct RevokeCredentialParams {
    pub credential: String,
    pub engine: String,
    pub organization: String,
    pub database: String,
    pub branch: String,
    pub external_id: String,
    pub successor: Option<String>,
}

#[derive(Deserialize)]
struct PostgresRoleResponse {
    id: String,
    username: String,
    password: String,
    access_host_url: String,
    database_name: String,
}

#[derive(Deserialize)]
struct MysqlPasswordResponse {
    id: String,
    username: String,
    plain_text: String,
    access_host_url: String,
}

#[derive(Deserialize)]
struct PlanetscaleErrorBody {
    #[serde(default)]
    code: String,
    #[serde(default)]
    message: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::mock_http_sender;

    mod create_credential;
    mod revoke_credential;
}
