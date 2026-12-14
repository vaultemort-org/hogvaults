use super::*;

pub async fn create_persistent_node_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    let storage = persistent_node::vault_storage(&params.volume_path, &params.node_id);
    persistent_node::write(&params.volume_path, &params.node_id, &params.node_token)?;
    agent::start(
        &params.agents,
        &params.node_id,
        params.node_token,
        storage,
        params.network,
    )
    .await;

    let persistent_node_ids =
        persistent_node::ids_in_vault(&params.volume_path, &params.root, &params.topic)?;

    Ok(CreatedPersistentNodeResponse {
        id: params.node_id,
        persistent_node_ids,
    })
}
