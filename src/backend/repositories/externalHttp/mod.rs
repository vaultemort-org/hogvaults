mod main;
mod url_override;

use std::{collections::BTreeMap, sync::OnceLock, time::Duration};

use reqwest::{
    Client, Method, RequestBuilder, Response,
    header::{HeaderName, HeaderValue},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};

use crate::utils::api_error::ApiError;

pub use main::send;

#[cfg(test)]
pub(crate) use url_override::with_overrides;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalHttpRequest {
    pub method: String,
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalHttpResponse {
    pub status: u16,
    pub body: String,
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    use super::*;

    mod send;
}
