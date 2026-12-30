mod main;
mod validator;

use std::collections::{BTreeMap, HashSet};

use reqwest::header::{HeaderName, HeaderValue};
use url::Url;

use crate::repositories::external_http::{self, ExternalHttpRequest, ExternalHttpResponse};
use validator::parse_params;

pub type UsecaseResult = Result<ExternalHttpResponse, String>;
pub use main::send_external_request_usecase;
pub use validator::RawParams;

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    use super::*;

    mod usecase;
    mod validator;
}
