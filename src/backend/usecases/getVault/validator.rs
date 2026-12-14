use super::*;

pub struct RawParams {
    pub token: Option<String>,
    pub volume_path: PathBuf,
    pub network: NetworkConfig,
    pub agents: Agents,
}

pub(super) struct Params {
    pub token: String,
    pub volume_path: PathBuf,
    pub replica: Storage,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, ApiError> {
    let token = validation::required_token(raw_params.token)?;
    let network = agent::add_local_persistent_nodes_to_network(
        raw_params.network,
        &raw_params.agents,
        &token,
    )
    .await;
    let replica = vault::sync_to_memory(network, &token).await?;
    vault::require_admin(&replica, &token).await?;

    Ok(Params {
        token,
        volume_path: raw_params.volume_path,
        replica,
    })
}
