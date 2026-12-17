mod main;
mod validator;

use vaultemort::Member;

use crate::utils::{validation, vaultemort_adapter, wasm_error::WasmError};
use validator::parse_params;

pub type UsecaseResult = Result<String, WasmError>;
pub use main::get_member_id_usecase;
pub use validator::RawParams;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod usecase;
    mod validator;
}
