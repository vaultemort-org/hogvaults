mod main;

use vaultemort::{NetworkConfig, Storage};

use crate::utils::{api_error::ApiError, vaultemort_adapter};

pub use main::{require_admin, sync_to_memory};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod require_admin;
    mod sync_to_memory;
}
