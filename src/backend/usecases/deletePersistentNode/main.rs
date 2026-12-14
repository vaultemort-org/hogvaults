use super::*;

pub async fn delete_persistent_node_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    agent::stop(&params.agents, &params.member_id).await;
    persistent_node::delete(&params.volume_path, &params.member_id)?;

    let node_ids = persistent_node::ids_in_vault(&params.volume_path, &params.root, &params.topic)?;
    Ok(node_ids)
}
