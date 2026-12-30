use std::{collections::BTreeMap, future::Future, pin::Pin};

use js_sys::{Function, Promise, Reflect};
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

use crate::utils::wasm_error::WasmError;

pub type ExternalHttpFuture =
    Pin<Box<dyn Future<Output = Result<ExternalHttpResponse, WasmError>>>>;
pub type ExternalHttpSender = Box<dyn Fn(ExternalHttpRequest) -> ExternalHttpFuture>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalHttpRequest {
    pub method: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalHttpResponse {
    pub status: u16,
    pub body: String,
}

pub fn from_js_function(send_http: Function) -> ExternalHttpSender {
    Box::new(move |request: ExternalHttpRequest| {
        let send_http = send_http.clone();
        Box::pin(async move {
            let request_json = serde_json::to_string(&request).map_err(|error| {
                WasmError::internal(format!("failed to serialize external request: {error}"))
            })?;

            let promise_value = send_http
                .call1(&JsValue::NULL, &JsValue::from_str(&request_json))
                .map_err(js_transport_error)?;

            let promise: Promise = promise_value.dyn_into().map_err(|_| {
                WasmError::internal("External HTTP transport must return a Promise.".to_owned())
            })?;

            let resolved = JsFuture::from(promise).await.map_err(js_transport_error)?;

            let response_json = resolved.as_string().ok_or_else(|| {
                WasmError::internal(
                    "External HTTP transport must resolve to a JSON string.".to_owned(),
                )
            })?;

            let response: ExternalHttpResponse =
                serde_json::from_str(&response_json).map_err(|error| {
                    WasmError::internal(format!("failed to decode external response: {error}"))
                })?;

            Ok(response)
        })
    })
}

// support
fn js_transport_error(value: JsValue) -> WasmError {
    let message = extract_js_message(&value);
    let status = Reflect::get(&value, &JsValue::from_str("status"))
        .ok()
        .and_then(|raw| raw.as_f64())
        .map(|num| num as u16);

    match status {
        Some(400) => WasmError::BadRequest(message),
        Some(401) => WasmError::Unauthorized(message),
        Some(409) => WasmError::StaleVault,
        Some(500) => WasmError::Internal(message),
        _ => WasmError::Provider(message),
    }
}

fn extract_js_message(value: &JsValue) -> String {
    if let Some(text) = value.as_string()
        && !text.trim().is_empty()
    {
        return text;
    }

    if let Ok(message) = Reflect::get(value, &JsValue::from_str("message"))
        && let Some(text) = message.as_string()
        && !text.trim().is_empty()
    {
        return text;
    }

    "External HTTP request failed.".to_owned()
}
