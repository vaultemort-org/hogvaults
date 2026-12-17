mod main;
mod validator;

use std::collections::BTreeMap;

use iroh::EndpointAddr;
use vaultemort::Member;

use crate::{
    repositories::node,
    utils::{validation, vaultemort_adapter, wasm_error::WasmError},
};
use validator::parse_params;

pub type NodeStatuses = BTreeMap<String, bool>;
pub type UsecaseResult = Result<NodeStatuses, WasmError>;
pub use main::check_nodes_status_usecase;
pub use validator::RawParams;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod validator;
}
