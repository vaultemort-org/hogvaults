use super::*;

pub fn sign_admin_request_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params)?;

    let root = validation::token_root(&params.token).to_owned();
    let topic = validation::token_topic(&params.token).to_owned();
    let peers = merge_peers(&params.token, params.extra_peers);
    let vault_id = vaultemort_adapter::vault_id(&params.member);
    let timestamp = current_timestamp()?;

    let joined_peers = peers.join(",");
    let message = format!(
        "hogvaults:v1:{}:{}:{}:{}:{}:{}:{}",
        params.action, root, joined_peers, topic, vault_id, timestamp, params.payload
    );
    let record = vaultemort_adapter::sign_for_member(&params.member, message.as_bytes());

    Ok(SignedAdminRequest {
        root,
        peers,
        topic,
        vault_id,
        action: params.action,
        payload: params.payload,
        timestamp,
        signer: record.signer.to_string(),
        signature: record.signature,
    })
}

// support
fn merge_peers(token: &str, extra_peers: Vec<String>) -> Vec<String> {
    let mut peers = validation::token_peer_ids(token);
    for peer_id in extra_peers {
        if !peers.contains(&peer_id) {
            peers.push(peer_id);
        }
    }

    peers
}

fn current_timestamp() -> Result<u64, WasmError> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| WasmError::internal(format!("System clock error: {error}")))?
        .as_secs();

    Ok(timestamp)
}
