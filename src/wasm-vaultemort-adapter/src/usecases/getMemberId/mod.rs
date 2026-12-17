mod main;
mod validator;

use vaultemort::{Member, identity};

use crate::utils::{validation, wasm_error::WasmError};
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
