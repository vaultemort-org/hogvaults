use super::*;

const AUTH_HEADER: &str = "x-hogvaults-auth";

pub fn build_router(state: AppState, frontend_directory: String) -> Router {
    Router::new()
        .route(
            "/api/nodes",
            get(list_persistent_nodes_usecase).post(create_persistent_node_usecase),
        )
        .route("/api/nodes/{id}", delete(delete_persistent_node_usecase))
        .route("/api/proxy", post(proxy_external_request_usecase))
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
async fn list_persistent_nodes_usecase(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<PersistentNodesResponse>, ApiError> {
    let auth = extract_auth(&headers);

    let response =
        list_persistent_nodes::list_persistent_nodes_usecase(list_persistent_nodes::RawParams {
            auth,
            volume_path: state.volume_path,
            network: state.network,
            agents: state.agents,
        })
        .await?;

    Ok(Json(response))
}

async fn create_persistent_node_usecase(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreatePersistentNodeRequest>,
) -> Result<Json<CreatedPersistentNodeResponse>, ApiError> {
    let auth = extract_auth(&headers);

    let response =
        create_persistent_node::create_persistent_node_usecase(create_persistent_node::RawParams {
            auth,
            volume_path: state.volume_path,
            network: state.network,
            agents: state.agents,
            node_token: body.token,
        })
        .await?;

    Ok(Json(response))
}

async fn delete_persistent_node_usecase(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(member_id): Path<String>,
) -> Result<Json<DeletedPersistentNodeResponse>, ApiError> {
    let auth = extract_auth(&headers);

    let response =
        delete_persistent_node::delete_persistent_node_usecase(delete_persistent_node::RawParams {
            auth,
            volume_path: state.volume_path,
            network: state.network,
            agents: state.agents,
            member_id,
        })
        .await?;

    Ok(Json(response))
}

async fn proxy_external_request_usecase(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<ExternalHttpRequest>,
) -> Result<Json<ProxiedResponse>, ApiError> {
    let auth = extract_auth(&headers);

    let response =
        proxy_external_request::proxy_external_request_usecase(proxy_external_request::RawParams {
            auth,
            network: state.network,
            agents: state.agents,
            request,
        })
        .await?;

    Ok(Json(response))
}

// support
fn extract_auth(headers: &HeaderMap) -> Option<String> {
    headers
        .get(AUTH_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}
