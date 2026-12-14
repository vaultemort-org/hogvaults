mod router;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware,
    routing::{delete, get},
};
use serde::Deserialize;
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

use crate::{
    usecases::{
        create_persistent_node::{self, CreatedPersistentNodeResponse},
        delete_persistent_node::{self, DeletedPersistentNodeResponse},
        list_persistent_nodes::{self, PersistentNodesResponse},
    },
    utils::{api_error::ApiError, app_state::AppState, middleware::limit_requests::limit_requests},
};

pub use router::build_router;

#[derive(Deserialize)]
struct CreatePersistentNodeRequest {
    token: String,
}

#[cfg(test)]
mod tests;
