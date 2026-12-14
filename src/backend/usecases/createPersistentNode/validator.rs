use super::*;

pub struct RawParams {
    pub auth: Option<String>,
    pub volume_path: PathBuf,
    pub network: NetworkConfig,
    pub agents: Agents,
    pub node_token: String,
}

pub(super) struct Params {
    pub root: String,
    pub topic: String,
    pub volume_path: PathBuf,
    pub network: NetworkConfig,
    pub agents: Agents,
    pub node_id: String,
    pub node_token: String,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, ApiError> {
    let node_id = vaultemort_adapter::member_id(&raw_params.node_token).unwrap_or_default();
    let verified = admin_auth::verify(raw_params.auth, "create_node", &node_id)?;

    let network = agent::add_local_persistent_nodes_to_network(
        raw_params.network.clone(),
        &raw_params.agents,
        &verified.topic,
    )
    .await;
    let replica = vault::sync_to_memory(network, &verified.sync_token).await?;
    vault::require_admin(&replica, &verified.sync_token, &verified.signer).await?;

    let node_id = vaultemort_adapter::member_id(&raw_params.node_token)?;
    if validation::token_root(&raw_params.node_token) != verified.root
        || validation::token_topic(&raw_params.node_token) != verified.topic
    {
        return Err(ApiError::BadRequest(
            "Node token does not belong to this vault.".to_owned(),
        ));
    }

    let admins = vaultemort_adapter::admins(&replica, &verified.sync_token).await?;
    if admins.contains(&node_id) {
        return Err(ApiError::BadRequest(
            "Persistent nodes cannot use an admin token.".to_owned(),
        ));
    }

    let existing =
        persistent_node::ids_in_vault(&raw_params.volume_path, &verified.root, &verified.topic)?;
    if existing.contains(&node_id) {
        return Err(ApiError::BadRequest(
            "Persistent node already exists.".to_owned(),
        ));
    }

    Ok(Params {
        root: verified.root,
        topic: verified.topic,
        volume_path: raw_params.volume_path,
        network: raw_params.network,
        agents: raw_params.agents,
        node_id,
        node_token: raw_params.node_token,
    })
}
