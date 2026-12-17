use super::*;

pub struct RawParams {
    pub token: String,
    pub peer_with_admin: bool,
    pub peer_with_persistent_nodes: bool,
    pub persistent_node_ids_json: String,
}

pub(super) struct Params {
    pub token: String,
    pub admin: Member,
    pub token_peers: Vec<EndpointAddr>,
    pub peer_with_admin: bool,
    pub persistent_node_peers: Vec<EndpointAddr>,
}

pub(super) fn parse_params(raw_params: RawParams) -> Result<Params, WasmError> {
    let admin = validation::parse_token(&raw_params.token)?;
    let token_peer_ids = token::peer_ids(&raw_params.token);
    let token_peers = validation::to_endpoint_addrs(&token_peer_ids)?;

    let mut persistent_node_peers = Vec::new();
    if raw_params.peer_with_persistent_nodes {
        let node_ids = validation::parse_json_ids(
            &raw_params.persistent_node_ids_json,
            "Invalid persistent node IDs",
        )?;
        persistent_node_peers = validation::to_endpoint_addrs(&node_ids)?;
    }

    Ok(Params {
        token: raw_params.token,
        admin,
        token_peers,
        peer_with_admin: raw_params.peer_with_admin,
        persistent_node_peers,
    })
}
