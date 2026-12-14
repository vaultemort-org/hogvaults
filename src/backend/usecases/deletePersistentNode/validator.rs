use super::*;

pub struct RawParams {
    pub token: Option<String>,
    pub volume_path: PathBuf,
    pub network: NetworkConfig,
    pub agents: Agents,
    pub member_id: String,
}

pub(super) struct Params {
    pub token: String,
    pub volume_path: PathBuf,
    pub agents: Agents,
    pub member_id: String,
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

    let member_id = raw_params.member_id;
    validation::member_id(&member_id)?;
    let node_ids = persistent_node::ids_in_vault(&raw_params.volume_path, &token)?;
    if !node_ids.contains(&member_id) {
        return Err(ApiError::BadRequest("Unknown persistent node.".to_owned()));
    }

    let labels = vaultemort_adapter::labels(&replica, &token).await?;
    if labels.contains_key(&member_id) {
        return Err(ApiError::BadRequest(
            "Remove the node label and publish the change before removing this node.".to_owned(),
        ));
    }

    Ok(Params {
        token,
        volume_path: raw_params.volume_path,
        agents: raw_params.agents,
        member_id,
    })
}
