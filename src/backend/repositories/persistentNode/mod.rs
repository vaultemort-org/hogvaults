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
