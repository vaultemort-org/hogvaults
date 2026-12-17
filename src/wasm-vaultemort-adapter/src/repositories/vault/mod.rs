mod main;

use std::collections::BTreeMap;

use iroh::EndpointAddr;
use serde::Serialize;
use vaultemort::{
    Member, Storage, VaultVersion,
    usecases::publish_vault::{Operation, Publication},
};

use crate::utils::{validation, vaultemort_adapter, wasm_error::WasmError};

pub use main::{generate_member, publish, read_snapshot, require_admin, sync_to_memory};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct VaultSnapshot {
    pub session_member_id: String,
    pub root_id: String,
    pub admin_ids: Vec<String>,
    pub is_admin: bool,
    pub vault_id: String,
    pub admins_version: u64,
    pub version: u64,
    pub secrets: BTreeMap<String, String>,
    pub members: BTreeMap<String, Vec<String>>,
    pub labels: BTreeMap<String, String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod read_snapshot;
    mod require_admin;
}
