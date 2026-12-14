use super::*;

pub async fn list_persistent_nodes_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    let node_ids = persistent_node::ids_in_vault(&params.volume_path, &params.root, &params.topic)?;
    Ok(node_ids)
}
