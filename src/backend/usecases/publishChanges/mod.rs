mod main;
mod validator;

use iroh::EndpointId;
use serde::{Deserialize, Serialize};
use vaultemort::{NetworkConfig, Storage, VaultVersion, usecases::publish_vault::Operation};

use crate::{
    repositories::{
        agent::{self, Agents},
        vault,
    },
    utils::{api_error::ApiError, validation, vaultemort_adapter},
};
use validator::parse_params;

pub type UsecaseResult = Result<PublishedChangesResponse, ApiError>;
pub use main::publish_changes_usecase;
pub use validator::{ChangeOperation, RawParams};

#[derive(Clone, Debug, Serialize)]
pub struct PublishedChangesResponse {
    pub vault_id: String,
    pub admins_version: u64,
    pub version: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod usecase;
    mod validator;
}
