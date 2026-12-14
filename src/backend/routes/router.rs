use super::*;

const TOKEN_HEADER: &str = "x-hogvaults-token";

pub fn build_router(state: AppState, frontend_directory: String) -> Router {
    Router::new()
        .route("/api/vault", get(get_vault_usecase))
        .route("/api/publish", post(publish_changes_usecase))
        .route("/api/members/generate", post(generate_member_usecase))
        .route("/api/nodes/{id}", delete(delete_persistent_node_usecase))
        .route_layer(DefaultBodyLimit::max(2 * 1024 * 1024))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            limit_requests,
        ))
        .route("/health", get(|| async { StatusCode::OK }))
        .fallback_service(ServeDir::new(frontend_directory))
        .with_state(state)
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

// routes
async fn get_vault_usecase(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<VaultResponse>, ApiError> {
    let token = extract_token(&headers);

    let response = get_vault::get_vault_usecase(get_vault::RawParams {
        token,
        volume_path: state.volume_path,
        network: state.network,
        agents: state.agents,
    })
    .await?;

    Ok(Json(response))
}

async fn publish_changes_usecase(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<PublishRequest>,
) -> Result<Json<PublishedChangesResponse>, ApiError> {
    let token = extract_token(&headers);

    let response = publish_changes::publish_changes_usecase(publish_changes::RawParams {
        token,
        network: state.network,
        agents: state.agents,
        expected_admins_version: body.expected_admins_version,
        expected_version: body.expected_version,
        operations: body.operations,
    })
    .await?;

    Ok(Json(response))
}

async fn generate_member_usecase(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<GenerateMemberRequest>,
) -> Result<Json<GeneratedMemberResponse>, ApiError> {
    let token = extract_token(&headers);

    let response = generate_member::generate_member_usecase(generate_member::RawParams {
        token,
        volume_path: state.volume_path,
        network: state.network,
        agents: state.agents,
        persistent: body.persistent,
        peer_with_admin: body.peer_with_admin,
        peer_with_persistent_nodes: body.peer_with_persistent_nodes,
    })
    .await?;

    Ok(Json(response))
}

async fn delete_persistent_node_usecase(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(member_id): Path<String>,
) -> Result<Json<DeletedPersistentNodeResponse>, ApiError> {
    let token = extract_token(&headers);

    let response =
        delete_persistent_node::delete_persistent_node_usecase(delete_persistent_node::RawParams {
            token,
            volume_path: state.volume_path,
            network: state.network,
            agents: state.agents,
            member_id,
        })
        .await?;

    Ok(Json(response))
}

// support
fn extract_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get(TOKEN_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}
