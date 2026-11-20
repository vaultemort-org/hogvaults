use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    usecases::get_token_usage_usecase::{
        ParamError, RawParams, UsecaseResult, get_token_usage_usecase,
    },
    utils::api_error::ApiError,
};

#[derive(Deserialize, Serialize)]
pub(crate) struct TokenUsageRequest {
    accessors: Vec<String>,
}

pub(crate) async fn token_usage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<TokenUsageRequest>,
) -> Response {
    let token = headers
        .get("X-Vault-Token")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let raw_params = RawParams {
        token,
        accessors: request.accessors,
    };
    let result = get_token_usage_usecase(&state, raw_params).await;

    match result {
        UsecaseResult::Success(payload) => Json(payload).into_response(),
        UsecaseResult::InvalidParams(ParamError::MissingToken) => {
            ApiError::new(StatusCode::UNAUTHORIZED, "Sign in to view token usage").into_response()
        }
        UsecaseResult::InvalidParams(ParamError::InvalidAccessors) => ApiError::new(
            StatusCode::BAD_REQUEST,
            "Provide between 1 and 100 valid token accessors",
        )
        .into_response(),
        UsecaseResult::InvalidParams(ParamError::NotTokenListAdministrator) => ApiError::new(
            StatusCode::FORBIDDEN,
            "Token usage requires token-list administrator permissions",
        )
        .into_response(),
        UsecaseResult::InvalidParams(ParamError::AuditQueryRunning) => ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "Another audit query is running",
        )
        .into_response(),
        UsecaseResult::Failure(error) => error.into_response(),
    }
}
