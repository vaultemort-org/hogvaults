mod main;

use std::collections::BTreeMap;

use vaultemort::{NetworkConfig, Storage, VaultVersion};

use crate::utils::{api_error::ApiError, vaultemort_adapter};

pub use main::{read, require_admin, sync_to_memory};

pub struct Vault {
    pub vault_id: String,
    pub version: VaultVersion,
    pub secrets: BTreeMap<String, String>,
    pub labels: BTreeMap<String, String>,
    pub members: BTreeMap<String, Vec<String>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use vaultemort::usecases::publish_vault::Operation;

    use crate::utils::test_support::*;

    mod read;
    mod require_admin;
    mod sync_to_memory;
}
