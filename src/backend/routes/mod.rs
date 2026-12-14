mod router;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware,
    routing::{delete, get, post},
};
use serde::Deserialize;
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

use crate::{
    usecases::{
        delete_persistent_node::{self, DeletedPersistentNodeResponse},
        generate_member::{self, GeneratedMemberResponse},
        get_vault::{self, VaultResponse},
        publish_changes::{self, ChangeOperation, PublishedChangesResponse},
    },
    utils::{api_error::ApiError, app_state::AppState, middleware::limit_requests::limit_requests},
};

pub use router::build_router;

#[derive(Deserialize)]
struct PublishRequest {
    expected_admins_version: u64,
    expected_version: u64,
    operations: Vec<ChangeOperation>,
}

#[derive(Deserialize)]
struct GenerateMemberRequest {
    #[serde(default)]
    persistent: bool,
    #[serde(default)]
    peer_with_admin: bool,
    #[serde(default)]
    peer_with_persistent_nodes: bool,
}

#[cfg(test)]
mod tests;
