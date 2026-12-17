mod main;
mod validator;

use iroh::EndpointAddr;
use serde::Serialize;
use vaultemort::identity;

use crate::{
    repositories::vault,
    utils::{validation, wasm_error::WasmError},
};
use validator::parse_params;

pub type UsecaseResult = Result<GeneratedMember, WasmError>;
pub use main::generate_member_usecase;
pub use validator::RawParams;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GeneratedMember {
    pub id: String,
    pub token: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod usecase;
    mod validator;
}
