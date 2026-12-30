use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;
use vaultemort::{PublishError, UsecaseError};

#[derive(Debug, PartialEq)]
pub enum ApiError {
    BadRequest(String),
    Unauthorized(String),
    StaleVault,
    Provider(String),
    RateLimited,
    Internal(InternalError),
}

#[derive(Debug, PartialEq)]
pub struct InternalError {
    pub detail: String,
    pub message: &'static str,
}

impl ApiError {
    pub fn internal(detail: String) -> Self {
        Self::Internal(InternalError {
            detail,
            message: "Operation failed on the server.",
        })
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            ApiError::BadRequest(message) => (StatusCode::BAD_REQUEST, "bad_request", message),
            ApiError::Unauthorized(message) => (StatusCode::UNAUTHORIZED, "unauthorized", message),
            ApiError::StaleVault => (
                StatusCode::CONFLICT,
                "stale_vault",
                "Vault changed on the server while you were editing. Reload the latest version before publishing.".to_owned(),
            ),
            ApiError::Provider(message) => (StatusCode::BAD_GATEWAY, "provider_error", message),
            ApiError::RateLimited => (
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "Too many requests. Please wait a moment and try again.".to_owned(),
            ),
            ApiError::Internal(error) => {
                eprintln!("{}", error.detail);
                (StatusCode::INTERNAL_SERVER_ERROR, "internal_error", error.message.to_owned())
            }
        };

        let body = json!({
            "code": code,
            "error": message,
        });
        (status, Json(body)).into_response()
    }
}

impl From<UsecaseError> for ApiError {
    fn from(error: UsecaseError) -> Self {
        match error {
            UsecaseError::InvalidParams(reason) => {
                ApiError::internal(format!("failed to execute Vaultemort request: {reason}"))
            }
            UsecaseError::Failure(source) => {
                if let Some(PublishError::StaleDraft) = source.downcast_ref::<PublishError>() {
                    return ApiError::StaleVault;
                }

                if let Some(PublishError::Unconfirmed { .. }) = source.downcast_ref() {
                    return ApiError::Internal(InternalError {
                        detail: format!("failed to confirm publication: {source:#}"),
                        message: "No peer confirmed the revision. Reload to check before retrying.",
                    });
                }

                ApiError::internal(format!("failed to execute Vaultemort request: {source:#}"))
            }
        }
    }
}
