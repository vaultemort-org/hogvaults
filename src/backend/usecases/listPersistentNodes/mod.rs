mod main;
mod validator;

use std::path::PathBuf;

use vaultemort::NetworkConfig;

use crate::{
    repositories::{
        agent::{self, Agents},
        persistent_node, vault,
    },
    utils::{admin_auth, api_error::ApiError},
};
use validator::parse_params;

pub type PersistentNodesResponse = Vec<String>;
pub type UsecaseResult = Result<PersistentNodesResponse, ApiError>;
pub use main::list_persistent_nodes_usecase;
pub use validator::RawParams;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod usecase;
    mod validator;
}
