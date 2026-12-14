mod main;
mod validator;

use std::path::PathBuf;

use serde::Serialize;
use vaultemort::NetworkConfig;

use crate::{
    repositories::{
        agent::{self, Agents},
        persistent_node, vault,
    },
    utils::{admin_auth, api_error::ApiError, validation, vaultemort_adapter},
};
use validator::parse_params;

pub type UsecaseResult = Result<CreatedPersistentNodeResponse, ApiError>;
pub use main::create_persistent_node_usecase;
pub use validator::RawParams;

#[derive(Clone, Debug, Serialize)]
pub struct CreatedPersistentNodeResponse {
    pub id: String,
    pub persistent_node_ids: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod usecase;
    mod validator;
}
