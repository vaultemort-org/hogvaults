use super::*;

pub async fn generate_member_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    let peer_ids = build_peer_list_for_new_member_token(
        &params.token,
        &params.volume_path,
        params.peer_with_admin,
        params.peer_with_persistent_nodes,
    )?;

    let member = vaultemort_adapter::generate_member(params.token, &peer_ids).await?;

    if params.persistent {
        let storage = persistent_node::vault_storage(&params.volume_path, &member.id);
        persistent_node::write(&params.volume_path, &member.id, &member.token)?;
        agent::start(
            &params.agents,
            &member.id,
            member.token.clone(),
            storage,
            params.network,
        )
        .await;
    }

    Ok(GeneratedMemberResponse {
        id: member.id,
        token: member.token,
        persistent: params.persistent,
    })
}

// support
fn build_peer_list_for_new_member_token(
    token: &str,
    volume_path: &Path,
    peer_with_admin: bool,
    peer_with_persistent_nodes: bool,
) -> Result<Vec<String>, ApiError> {
    let mut peer_ids = validation::token_peer_ids(token);

    if peer_with_admin {
        let admin_id = vaultemort_adapter::member_id(token)?;
        peer_ids.push(admin_id);
    }

    if peer_with_persistent_nodes {
        let node_ids = persistent_node::ids_in_vault(volume_path, token)?;
        peer_ids.extend(node_ids);
    }

    Ok(peer_ids)
}
