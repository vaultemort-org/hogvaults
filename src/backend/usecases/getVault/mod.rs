mod main;
mod validator;

use std::{collections::BTreeMap, path::PathBuf};

use serde::Serialize;
use vaultemort::{NetworkConfig, Storage};

use crate::{
    repositories::{
        agent::{self, Agents},
        persistent_node, vault,
    },
    utils::{api_error::ApiError, validation, vaultemort_adapter},
};
use validator::parse_params;

pub type UsecaseResult = Result<VaultResponse, ApiError>;
pub use main::get_vault_usecase;
pub use validator::RawParams;

#[derive(Clone, Debug, Serialize)]
pub struct VaultResponse {
    pub session_member_id: String,
    pub vault_id: String,
    pub admins_version: u64,
    pub version: u64,
    pub secrets: BTreeMap<String, String>,
    pub members: BTreeMap<String, Vec<String>>,
    pub labels: BTreeMap<String, String>,
    pub persistent_node_ids: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod usecase;
    mod validator;
}
