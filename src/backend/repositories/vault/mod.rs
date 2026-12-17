mod main;

use std::sync::Arc;

use tokio_util::sync::CancellationToken;
use vaultemort::{
    NetworkConfig, Storage, SyncOptions, UsecaseError,
    usecases::{
        list_admins::{self, list_admins_usecase},
        sync_vault::{self, AgentEvent, sync_vault_usecase},
        vault_status::ParamError,
    },
};

use crate::utils::api_error::{ApiError, InternalError};

pub use main::{admins, require_admin, sync_to_memory};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::{test_support::*, validation};

    mod admins;
    mod require_admin;
    mod sync_to_memory;
}
