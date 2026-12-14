mod main;

use std::{fs, path::Path};

use vaultemort::Storage;

use crate::utils::{api_error::ApiError, storage, validation};

const TOKEN_FILE: &str = "token";
const VAULT_FILE: &str = "vaultemort.json";

pub use main::{delete, ids_in_vault, list, vault_storage, write};

pub struct PersistentNode {
    pub id: String,
    pub token: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    use crate::utils::test_support::*;

    mod delete;
    mod ids_in_vault;
    mod list;
    mod vault_storage;
    mod write;
}
