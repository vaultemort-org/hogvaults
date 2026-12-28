mod main;
mod validator;

use iroh::EndpointAddr;
use serde::{Deserialize, Serialize};
use vaultemort::{Storage, VaultVersion, usecases::publish_vault::Operation};

use crate::{
    repositories::{agent, vault},
    utils::{validation, wasm_error::WasmError},
};
use validator::parse_params;

pub type UsecaseResult = Result<PublishedVault, WasmError>;
pub use main::publish_changes_usecase;
pub use validator::RawParams;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PublishedVault {
    pub vault_id: String,
    pub admins_version: u64,
    pub version: u64,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ChangeOperation {
    Set { path: String, value: String },
    Delete { path: String },
    SetMetadata { key: String, value: String },
    RemoveMetadata { key: String },
    AddMember { path: String, id: String },
    RemoveMember { path: String, id: String },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod validator;
}
