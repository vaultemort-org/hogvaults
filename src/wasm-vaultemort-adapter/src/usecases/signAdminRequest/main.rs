use super::*;

pub fn sign_admin_request_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params)?;

    let root = token::root(&params.token).to_owned();
    let topic = token::topic(&params.token).to_owned();
    let peers = merge_peers(&params.token, params.extra_peers);
    let vault_id = identity::vault_id(&params.member);
    let timestamp = current_timestamp()?;

    let action = &params.action;
    let payload = &params.payload;
    let joined_peers = peers.join(",");
    let message = format!(
        "hogvaults:v1:{action}:{root}:{joined_peers}:{topic}:{vault_id}:{timestamp}:{payload}"
    );
    let record = identity::sign_for_member(&params.member, message.as_bytes());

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
fn merge_peers(raw_token: &str, extra_peers: Vec<String>) -> Vec<String> {
    let mut peers = token::peer_ids(raw_token);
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
        .map_err(|error| WasmError::internal(format!("failed to read system clock: {error}")))?
        .as_secs();

    Ok(timestamp)
}
