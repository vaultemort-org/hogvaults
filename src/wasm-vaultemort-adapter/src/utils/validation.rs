use iroh::{EndpointAddr, EndpointId};
use vaultemort::{Member, identity};

use crate::utils::wasm_error::WasmError;

pub fn parse_token(token: &str) -> Result<Member, WasmError> {
    let member = identity::parse_token(Some(token))
        .map_err(|_| WasmError::Unauthorized("Invalid Vaultemort token.".to_owned()))?;
    Ok(member)
}

pub fn parse_peer_addrs(peer_ids_json: &str) -> Result<Vec<EndpointAddr>, WasmError> {
    let peer_ids = parse_json_ids(peer_ids_json, "Invalid peer IDs")?;
    let peers = to_endpoint_addrs(&peer_ids)?;
    Ok(peers)
}

pub fn parse_json_ids(raw_json: &str, error_prefix: &str) -> Result<Vec<String>, WasmError> {
    let values = serde_json::from_str(raw_json)
        .map_err(|error| WasmError::BadRequest(format!("{error_prefix}: {error}")))?;
    Ok(values)
}

pub fn to_endpoint_addrs(peer_ids: &[String]) -> Result<Vec<EndpointAddr>, WasmError> {
    let mut peers = Vec::with_capacity(peer_ids.len());
    for peer_id in peer_ids {
        let id = peer_id.parse::<EndpointId>().map_err(|error| {
            WasmError::BadRequest(format!("Invalid peer ID {peer_id}: {error}"))
        })?;
        peers.push(EndpointAddr::new(id));
    }

    Ok(peers)
}

pub fn require_non_blank(value: &str, message: &str) -> Result<(), WasmError> {
    if value.trim().is_empty() {
        return Err(WasmError::BadRequest(message.to_owned()));
    }

    Ok(())
}

pub fn require_valid_uri_query(query: &str) -> Result<(), WasmError> {
    let has_invalid = query
        .bytes()
        .any(|byte| byte <= 0x20 || byte == 0x7f || byte == b'#');
    if has_invalid {
        return Err(WasmError::BadRequest(
            "URI query parameters cannot contain spaces, '#', or control characters.".to_owned(),
        ));
    }

    Ok(())
}
