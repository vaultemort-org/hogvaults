mod main;
mod validator;

use std::collections::{BTreeMap, HashSet};

use reqwest::header::{HeaderName, HeaderValue};
use sha2::{Digest, Sha256};
use url::Url;
use vaultemort::NetworkConfig;

use crate::{
    repositories::{
        agent::{self, Agents},
        external_http::{self, ExternalHttpRequest, ExternalHttpResponse},
        vault,
    },
    utils::{admin_auth, api_error::ApiError},
};
use validator::parse_params;

pub type UsecaseResult = Result<ProxiedResponse, ApiError>;
pub type ProxiedResponse = ExternalHttpResponse;
pub use main::proxy_external_request_usecase;
pub use validator::RawParams;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_support::*;

    mod usecase;
    mod validator;
}
