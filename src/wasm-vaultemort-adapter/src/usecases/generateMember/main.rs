use super::*;

pub async fn generate_member_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params)?;

    let mut peers = params.token_peers;
    if params.peer_with_admin {
        peers.push(EndpointAddr::new(identity::id(&params.admin)));
    }

    peers.extend(params.persistent_node_peers);

    let member = vault::generate_member(peers, params.token).await?;

    let id = identity::id(&member).to_string();
    let token = identity::token(&member);

    Ok(GeneratedMember { id, token })
}
