mod main;
mod validator;

use serde::Deserialize;

use crate::{
    repositories::fly::{self, DeployTokenParams, IssuedToken},
    utils::{external_http::ExternalHttpSender, validation, wasm_error::WasmError},
};
use validator::parse_params;

pub type UsecaseResult = Result<IssuedTokenResponse, WasmError>;
pub type IssuedTokenResponse = IssuedToken;
pub use main::issue_provider_token_usecase;
pub use validator::RawParams;

#[derive(Deserialize)]
struct RawIssueRequest {
    provider: String,
    credential: String,
    app: String,
    name: String,
    #[serde(default)]
    expiry_hours: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::{external_http::ExternalHttpResponse, test_support::mock_http_sender};

    mod usecase;
    mod validator;
}
