mod main;
mod validator;

use std::path::PathBuf;

use vaultemort::NetworkConfig;

use crate::{
    repositories::{
        agent::{self, Agents},
        persistent_node, vault,
    },
    utils::{admin_auth, api_error::ApiError, validation},
};
use validator::parse_params;

pub type DeletedPersistentNodeResponse = Vec<String>;
pub type UsecaseResult = Result<DeletedPersistentNodeResponse, ApiError>;
pub use main::delete_persistent_node_usecase;
pub use validator::RawParams;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod usecase;
    mod validator;
}
