mod main;
mod validator;

use std::path::{Path, PathBuf};

use serde::Serialize;
use vaultemort::NetworkConfig;

use crate::{
    repositories::{
        agent::{self, Agents},
        persistent_node, vault,
    },
    utils::{api_error::ApiError, validation, vaultemort_adapter},
};
use validator::parse_params;

pub type UsecaseResult = Result<GeneratedMemberResponse, ApiError>;
pub use main::generate_member_usecase;
pub use validator::RawParams;

#[derive(Clone, Debug, Serialize)]
pub struct GeneratedMemberResponse {
    pub id: String,
    pub token: String,
    pub persistent: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;
    use vaultemort::identity;

    mod usecase;
    mod validator;
}
