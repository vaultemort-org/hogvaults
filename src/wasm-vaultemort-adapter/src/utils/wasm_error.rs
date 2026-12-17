use serde::Serialize;
use vaultemort::{PublishError, UsecaseError};
use wasm_bindgen::JsValue;

#[derive(Debug, PartialEq)]
pub enum WasmError {
    BadRequest(String),
    Unauthorized(String),
    StaleVault,
    Internal(String),
}

#[derive(Serialize)]
struct ErrorPayload {
    status: u16,
    code: &'static str,
    message: String,
}

impl WasmError {
    pub fn internal(message: String) -> Self {
        Self::Internal(message)
    }

    pub fn to_payload(&self) -> (u16, &'static str, String) {
        match self {
            WasmError::BadRequest(message) => (400, "bad_request", message.clone()),
            WasmError::Unauthorized(message) => (401, "unauthorized", message.clone()),
            WasmError::StaleVault => (
                409,
                "stale_vault",
                "Vault changed on the server while you were editing. Reload the latest version before publishing."
                    .to_owned(),
            ),
            WasmError::Internal(message) => (500, "internal_error", message.clone()),
        }
    }
}

impl From<UsecaseError> for WasmError {
    fn from(error: UsecaseError) -> Self {
        match error {
            UsecaseError::InvalidParams(other) => WasmError::BadRequest(other.to_string()),
            UsecaseError::Failure(source) => {
                if let Some(PublishError::StaleDraft) = source.downcast_ref::<PublishError>() {
                    return WasmError::StaleVault;
                }

                if let Some(PublishError::Unconfirmed { .. }) = source.downcast_ref() {
                    return WasmError::internal(
                        "No peer confirmed the revision. Reload to check before retrying."
                            .to_owned(),
                    );
                }

                WasmError::internal(source.to_string())
            }
        }
    }
}

pub fn encode_error(error: &WasmError) -> String {
    let (status, code, message) = error.to_payload();
    let payload = ErrorPayload {
        status,
        code,
        message: message.clone(),
    };

    serde_json::to_string(&payload).unwrap_or(message)
}

pub fn to_js_json<T: Serialize>(result: Result<T, WasmError>) -> Result<String, JsValue> {
    match result {
        Ok(value) => serde_json::to_string(&value)
            .map_err(|error| JsValue::from_str(&error.to_string())),
        Err(error) => {
            let encoded = encode_error(&error);
            Err(JsValue::from_str(&encoded))
        }
    }
}
