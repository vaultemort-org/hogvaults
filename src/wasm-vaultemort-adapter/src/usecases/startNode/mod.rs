mod main;
mod validator;

use std::collections::BTreeMap;

use iroh::EndpointAddr;
use serde::Serialize;
use vaultemort::{Member, identity};

use crate::{
    repositories::{agent, vault},
    utils::{token, validation, wasm_error::WasmError},
};
use validator::parse_params;

pub type UsecaseResult = Result<StartedVaultSnapshot, WasmError>;
pub use main::start_node_usecase;
pub use validator::RawParams;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StartedVaultSnapshot {
    pub session_member_id: String,
    pub root_id: String,
    pub admin_ids: Vec<String>,
    pub is_admin: bool,
    pub vault_id: String,
    pub admins_version: u64,
    pub version: u64,
    pub secrets: BTreeMap<String, String>,
    pub members: BTreeMap<String, Vec<String>>,
    pub metadata: BTreeMap<String, String>,
    pub encrypted_vault: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod usecase;
    mod validator;
}
