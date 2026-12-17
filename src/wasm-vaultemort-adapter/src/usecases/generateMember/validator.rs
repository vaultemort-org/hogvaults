use super::*;

pub struct RawParams {
    pub token: String,
    pub peer_with_admin: bool,
    pub peer_with_persistent_nodes: bool,
    pub persistent_node_ids_json: String,
}

pub(super) struct Params {
    pub token: String,
    pub peers: Vec<EndpointAddr>,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, WasmError> {
    let admin = validation::parse_token(&raw_params.token)?;
    let mut peer_ids = validation::token_peer_ids(&raw_params.token);

    if raw_params.peer_with_admin {
        peer_ids.push(vaultemort_adapter::member_id(&admin));
    }

    if raw_params.peer_with_persistent_nodes {
        let node_ids = validation::parse_string_list(
            &raw_params.persistent_node_ids_json,
            "Invalid persistent node IDs",
        )?;
        peer_ids.extend(node_ids);
    }

    let peers = validation::to_endpoint_addrs(&peer_ids)?;

    Ok(Params {
        token: raw_params.token,
        peers,
    })
}
