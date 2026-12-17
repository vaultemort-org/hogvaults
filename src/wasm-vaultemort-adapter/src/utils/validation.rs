use iroh::{EndpointAddr, EndpointId};
use vaultemort::{Member, identity};

use crate::utils::wasm_error::WasmError;

pub fn parse_token(token: &str) -> Result<Member, WasmError> {
    let member = identity::parse_token(Some(token))
        .map_err(|_| WasmError::Unauthorized("Invalid Vaultemort token.".to_owned()))?;
    Ok(member)
}

pub fn parse_peer_addrs(peer_ids_json: &str) -> Result<Vec<EndpointAddr>, WasmError> {
    let peer_ids = parse_string_list(peer_ids_json, "Invalid peer IDs")?;
    let peers = to_endpoint_addrs(&peer_ids)?;
    Ok(peers)
}

pub fn parse_string_list(raw_json: &str, error_prefix: &str) -> Result<Vec<String>, WasmError> {
    let values = serde_json::from_str(raw_json)
        .map_err(|error| WasmError::BadRequest(format!("{error_prefix}: {error}")))?;
    Ok(values)
}

pub fn to_endpoint_addrs(peer_ids: &[String]) -> Result<Vec<EndpointAddr>, WasmError> {
    let mut peers = Vec::with_capacity(peer_ids.len());
    for peer_id in peer_ids {
        let id = peer_id
            .parse::<EndpointId>()
            .map_err(|error| WasmError::BadRequest(format!("Invalid peer ID {peer_id}: {error}")))?;
        peers.push(EndpointAddr::new(id));
    }

    Ok(peers)
}

// Vaultemort tokens encode root.[peers.]topic.key.
pub fn token_root(token: &str) -> &str {
    token.split('.').next().unwrap_or_default()
}

pub fn token_topic(token: &str) -> &str {
    token.rsplit('.').nth(1).unwrap_or_default()
}

pub fn token_peer_ids(token: &str) -> Vec<String> {
    let fields: Vec<&str> = token.split('.').collect();
    if fields.len() < 3 {
        return Vec::new();
    }

    let mut peers = Vec::with_capacity(fields.len() - 3);
    for field in &fields[1..fields.len() - 2] {
        peers.push((*field).to_owned());
    }

    peers
}
