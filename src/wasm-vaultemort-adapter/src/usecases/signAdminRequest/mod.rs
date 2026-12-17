mod main;
mod validator;

use serde::Serialize;
use vaultemort::{Member, identity};
use web_time::{SystemTime, UNIX_EPOCH};

use crate::utils::{token, validation, wasm_error::WasmError};
use validator::parse_params;

pub type UsecaseResult = Result<SignedAdminRequest, WasmError>;
pub use main::sign_admin_request_usecase;
pub use validator::RawParams;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SignedAdminRequest {
    pub root: String,
    pub peers: Vec<String>,
    pub topic: String,
    pub vault_id: String,
    pub action: String,
    pub payload: String,
    pub timestamp: u64,
    pub signer: String,
    pub signature: String,
}

#[cfg(test)]
mod tests {
    use vaultemort::identity::SignatureRecord;

    use super::*;
    use crate::utils::test_support::*;

    mod usecase;
    mod validator;
}
