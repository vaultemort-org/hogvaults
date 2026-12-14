use super::*;

pub struct RawParams {
    pub auth: Option<String>,
    pub volume_path: PathBuf,
    pub network: NetworkConfig,
    pub agents: Agents,
    pub member_id: String,
}

pub(super) struct Params {
    pub root: String,
    pub topic: String,
    pub volume_path: PathBuf,
    pub agents: Agents,
    pub member_id: String,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, ApiError> {
    let member_id = raw_params.member_id;
    let verified = admin_auth::verify(raw_params.auth, "delete_node", &member_id)?;
    let network = agent::add_local_persistent_nodes_to_network(
        raw_params.network,
        &raw_params.agents,
        &verified.topic,
    )
    .await;
    let replica = vault::sync_to_memory(network, &verified.sync_token).await?;
    vault::require_admin(&replica, &verified.sync_token, &verified.signer).await?;

    validation::member_id(&member_id)?;
    let node_ids =
        persistent_node::ids_in_vault(&raw_params.volume_path, &verified.root, &verified.topic)?;
    if !node_ids.contains(&member_id) {
        return Err(ApiError::BadRequest("Unknown persistent node.".to_owned()));
    }

    Ok(Params {
        root: verified.root,
        topic: verified.topic,
        volume_path: raw_params.volume_path,
        agents: raw_params.agents,
        member_id,
    })
}
