mod main;
mod validator;

use std::path::PathBuf;

use vaultemort::NetworkConfig;

use crate::{
    repositories::{
        agent::{self, Agents},
        persistent_node, vault,
    },
    utils::{api_error::ApiError, validation, vaultemort_adapter},
};
use validator::parse_params;

pub type UsecaseResult = Result<DeletedPersistentNodeResponse, ApiError>;
pub use main::delete_persistent_node_usecase;
pub use validator::RawParams;

pub type DeletedPersistentNodeResponse = Vec<String>;
