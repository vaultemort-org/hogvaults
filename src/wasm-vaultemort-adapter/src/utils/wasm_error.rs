use serde::Serialize;
use vaultemort::{PublishError, UsecaseError};
use wasm_bindgen::JsValue;

#[derive(Debug, PartialEq)]
pub enum WasmError {
    BadRequest(String),
    Unauthorized(String),
    StaleVault,
    Provider(String),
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
    let payload = match error {
        WasmError::BadRequest(message) => ErrorPayload {
            status: 400,
            code: "bad_request",
            message: message.clone(),
        },
        WasmError::Unauthorized(message) => ErrorPayload {
            status: 401,
            code: "unauthorized",
            message: message.clone(),
        },
        WasmError::StaleVault => ErrorPayload {
            status: 409,
            code: "stale_vault",
            message: "Vault changed on the server while you were editing. Reload the latest version before publishing."
                .to_owned(),
        },
        WasmError::Provider(message) => ErrorPayload {
            status: 502,
            code: "provider_error",
            message: message.clone(),
        },
        WasmError::Internal(message) => ErrorPayload {
            status: 500,
            code: "internal_error",
            message: message.clone(),
        },
    };

    serde_json::to_string(&payload).expect("error payload serializes")
}

pub fn to_js_json<T: Serialize>(result: Result<T, WasmError>) -> Result<String, JsValue> {
    match result {
        Ok(value) => {
            serde_json::to_string(&value).map_err(|error| JsValue::from_str(&error.to_string()))
        }
        Err(error) => {
            let encoded = encode_error(&error);
            Err(JsValue::from_str(&encoded))
        }
    }
}
