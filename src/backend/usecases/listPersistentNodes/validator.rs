use super::*;

pub struct RawParams {
    pub auth: Option<String>,
    pub volume_path: PathBuf,
    pub network: NetworkConfig,
    pub agents: Agents,
}

pub(super) struct Params {
    pub root: String,
    pub topic: String,
    pub volume_path: PathBuf,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, ApiError> {
    let verified = admin_auth::verify(raw_params.auth, "list_nodes", "")?;

    let local_ids =
        persistent_node::ids_in_vault(&raw_params.volume_path, &verified.root, &verified.topic)?;
    if !local_ids.is_empty() {
        let network = agent::add_local_persistent_nodes_to_network(
            raw_params.network,
            &raw_params.agents,
            &verified.topic,
        )
        .await;
        let replica = vault::sync_to_memory(network, &verified.sync_token).await?;
        vault::require_admin(&replica, &verified.sync_token, &verified.signer).await?;
    }

    Ok(Params {
        root: verified.root,
        topic: verified.topic,
        volume_path: raw_params.volume_path,
    })
}
