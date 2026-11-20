use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderValue, StatusCode, header},
    middleware,
    routing::{get, post},
};
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

use crate::{UiState, routes::vault_actions, utils::middleware::limit_requests};

#[cfg(test)]
#[path = "routes/_tests/split.rs"]
mod tests;

pub(crate) fn frontend(state: UiState, frontend_directory: String) -> Router {
    let routes = Router::new()
        .route("/api/vault/status", get(vault_actions::action))
        .route("/api/vault/apps", get(vault_actions::action))
        .route(
            "/api/vault/secrets/{name}",
            get(vault_actions::action).post(vault_actions::action),
        )
        .route(
            "/api/vault/metadata/{name}",
            get(vault_actions::action)
                .post(vault_actions::action)
                .delete(vault_actions::action),
        )
        .route("/api/vault/login/{name}", post(vault_actions::action))
        .route(
            "/api/vault/session",
            get(vault_actions::action).delete(vault_actions::action),
        )
        .route(
            "/api/vault/tokens",
            get(vault_actions::action).post(vault_actions::action),
        )
        .route("/api/vault/lookup-token", post(vault_actions::action))
        .route("/api/vault/revoke-token", post(vault_actions::action))
        .route(
            "/api/vault/app-policy/{name}",
            axum::routing::put(vault_actions::action),
        )
        .route("/api/token-usage", post(vault_actions::token_usage))
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(
            state.requests.clone(),
            limit_requests,
        ))
        .fallback_service(ServeDir::new(frontend_directory))
        .route("/health", get(|| async { StatusCode::OK }))
        .with_state(state);

    with_response_headers(routes)
}

pub(crate) fn with_response_headers(routes: Router) -> Router {
    routes
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
}
