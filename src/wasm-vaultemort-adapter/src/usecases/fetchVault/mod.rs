mod main;
mod validator;

use iroh::EndpointAddr;
use vaultemort::Member;

use crate::{
    repositories::vault::{self, VaultSnapshot},
    utils::{validation, wasm_error::WasmError},
};
use validator::parse_params;

pub type UsecaseResult = Result<VaultSnapshot, WasmError>;
pub use main::fetch_vault_usecase;
pub use validator::RawParams;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod validator;
}
