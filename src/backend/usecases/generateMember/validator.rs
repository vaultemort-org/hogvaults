use super::*;

pub struct RawParams {
    pub token: Option<String>,
    pub volume_path: PathBuf,
    pub network: NetworkConfig,
    pub agents: Agents,
    pub persistent: bool,
    pub peer_with_admin: bool,
    pub peer_with_persistent_nodes: bool,
}

pub(super) struct Params {
    pub token: String,
    pub volume_path: PathBuf,
    pub network: NetworkConfig,
    pub agents: Agents,
    pub persistent: bool,
    pub peer_with_admin: bool,
    pub peer_with_persistent_nodes: bool,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, ApiError> {
    let token = validation::required_token(raw_params.token)?;
    let network = agent::add_local_persistent_nodes_to_network(
        raw_params.network.clone(),
        &raw_params.agents,
        &token,
    )
    .await;
    let replica = vault::sync_to_memory(network, &token).await?;
    vault::require_admin(&replica, &token).await?;

    Ok(Params {
        token,
        volume_path: raw_params.volume_path,
        network: raw_params.network,
        agents: raw_params.agents,
        persistent: raw_params.persistent,
        peer_with_admin: raw_params.peer_with_admin,
        peer_with_persistent_nodes: raw_params.peer_with_persistent_nodes,
    })
}
