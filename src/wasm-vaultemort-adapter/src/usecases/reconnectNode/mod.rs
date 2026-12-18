mod main;

use crate::{repositories::agent, utils::wasm_error::WasmError};

pub type UsecaseResult = Result<bool, WasmError>;
pub use main::reconnect_node_usecase;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod usecase;
}
