use super::*;

pub struct RawParams {
    pub token: String,
    pub peer_ids_json: String,
    pub expected_admins_version: u64,
    pub expected_version: u64,
    pub operations_json: String,
}

pub(super) struct Params {
    pub token: String,
    pub peers: Vec<EndpointAddr>,
    pub replica: Storage,
    pub expected_admins_version: u64,
    pub expected_version: u64,
    pub changes: Vec<ChangeOperation>,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, WasmError> {
    validation::parse_token(&raw_params.token)?;

    // Validate payload and peer IDs before syncing over the network.
    let changes: Vec<ChangeOperation> = serde_json::from_str(&raw_params.operations_json)
        .map_err(|error| WasmError::BadRequest(format!("Invalid operations payload: {error}")))?;
    if changes.is_empty() {
        return Err(WasmError::BadRequest(
            "At least one change is required.".to_owned(),
        ));
    }

    let peers = validation::parse_peer_addrs(&raw_params.peer_ids_json)?;
    let replica = vault::sync_to_memory(peers.clone(), &raw_params.token).await?;
    vault::require_admin(&replica, &raw_params.token).await?;

    Ok(Params {
        token: raw_params.token,
        peers,
        replica,
        expected_admins_version: raw_params.expected_admins_version,
        expected_version: raw_params.expected_version,
        changes,
    })
}
