mod main;

use std::{collections::BTreeMap, time::Duration};

use iroh::EndpointAddr;
use vaultemort::{
    Member, NetworkConfig, Storage, SyncOptions, UsecaseError, VaultVersion,
    usecases::{
        export_vault::{self, export_vault_usecase},
        generate_member_id::{self, generate_member_id_usecase},
        list_admins::{self, list_admins_usecase},
        list_members::{self, list_members_usecase},
        list_metadata::{self, list_metadata_usecase},
        list_secrets::{self, list_secrets_usecase},
        publish_vault::{self, Operation, Publication, publish_vault_usecase},
        sync_vault::{self, sync_vault_usecase},
        vault_status::{self, ParamError, vault_status_usecase},
    },
};

use crate::utils::wasm_error::WasmError;

const SYNC_TIMEOUT: Duration = Duration::from_secs(15);

pub use main::{generate_member, publish, read_snapshot, require_admin, sync_to_memory};

#[derive(Clone, Debug, PartialEq)]
pub struct VaultData {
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
    use vaultemort::SignedVault;
    use crate::utils::test_support::*;

    mod read_snapshot;
    mod require_admin;
}
