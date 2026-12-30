mod main;
mod validator;

use serde::Deserialize;

use crate::{
    repositories::rotation_provider::{self, IssuedToken, RotationProvider},
    utils::{external_http::ExternalHttpSender, wasm_error::WasmError},
};
use validator::parse_params;

pub type UsecaseResult = Result<IssuedTokenResponse, WasmError>;
pub type IssuedTokenResponse = IssuedToken;
pub use main::issue_provider_token_usecase;
pub use validator::RawParams;

#[derive(Deserialize)]
struct RawProviderEnvelope {
    provider: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::{external_http::ExternalHttpResponse, test_support::mock_http_sender};

    mod usecase;
    mod validator;
}
