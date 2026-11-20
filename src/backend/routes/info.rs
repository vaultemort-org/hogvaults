use axum::{extract::State, http::StatusCode};

use crate::{
    AppState,
    usecases::{
        get_health_usecase::{self, get_health_usecase},
        get_readiness_usecase::{self, get_readiness_usecase},
    },
};

pub(crate) async fn health(State(state): State<AppState>) -> (StatusCode, &'static str) {
    let result = get_health_usecase(&state).await;

    match result {
        get_health_usecase::UsecaseResult::Success(payload) => {
            if payload.is_reachable {
                (StatusCode::OK, "Vault process reachable")
            } else {
                (StatusCode::SERVICE_UNAVAILABLE, "Vault process unavailable")
            }
        }
    }
}

pub(crate) async fn ready(State(state): State<AppState>) -> StatusCode {
    let result = get_readiness_usecase(&state).await;

    match result {
        get_readiness_usecase::UsecaseResult::Success(payload) => {
            if payload.is_ready {
                StatusCode::OK
            } else {
                StatusCode::SERVICE_UNAVAILABLE
            }
        }
    }
}
