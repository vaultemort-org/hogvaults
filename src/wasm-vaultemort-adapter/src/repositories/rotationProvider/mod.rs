mod main;

use std::{future::Future, pin::Pin};

use serde::{Deserialize, Serialize};

use crate::{
    repositories::{fly, planetscale},
    utils::{external_http::ExternalHttpSender, wasm_error::WasmError},
};

pub use main::find;

pub type IssueFuture<'a> = Pin<Box<dyn Future<Output = Result<IssuedToken, WasmError>> + 'a>>;
pub type RevokeFuture<'a> = Pin<Box<dyn Future<Output = Result<(), WasmError>> + 'a>>;
pub type ValidateRequestFn = fn(&str) -> Result<(), WasmError>;
pub type IssueFn = for<'a> fn(&'a ExternalHttpSender, &'a str) -> IssueFuture<'a>;
pub type RevokeFn = for<'a> fn(&'a ExternalHttpSender, &'a str) -> RevokeFuture<'a>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuedToken {
    pub secret_value: String,
    pub external_id: String,
}

pub struct RotationProvider {
    pub id: &'static str,
    pub validate_issue: ValidateRequestFn,
    pub issue: IssueFn,
    pub validate_revoke: ValidateRequestFn,
    pub revoke: RevokeFn,
}

#[cfg(test)]
mod tests {
    use super::*;

    mod find;
}
