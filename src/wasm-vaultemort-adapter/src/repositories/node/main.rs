use super::*;

pub async fn probe_status(
    vault_id: &str,
    peers: Vec<EndpointAddr>,
) -> Result<BTreeMap<String, bool>, WasmError> {
    // Mirrors vaultemort's private confirmation_protocol(); AcceptedRevision never calls remember_peer.
    let protocol = format!("vaultemort/accepted/1/{vault_id}");

    let endpoint = Endpoint::builder(presets::N0)
        .bind()
        .await
        .map_err(|error| WasmError::internal(format!("Failed to start status endpoint: {error}")))?;

    let statuses: BTreeMap<String, bool> = stream::iter(peers)
        .map(|peer| {
            let endpoint = endpoint.clone();
            let protocol = protocol.clone();
            async move {
                let id = peer.id.to_string();
                let online = is_node_reachable(&endpoint, peer, &protocol).await;
                (id, online)
            }
        })
        .buffered_unordered(MAX_CONCURRENT_STATUS_CHECKS)
        .collect()
        .await;

    endpoint.close().await;

    Ok(statuses)
}

// support
async fn is_node_reachable(endpoint: &Endpoint, peer: EndpointAddr, protocol: &str) -> bool {
    let connect = endpoint.connect(peer, protocol.as_bytes());
    let Ok(Ok(connection)) = time::timeout(NODE_STATUS_TIMEOUT, connect).await else {
        return false;
    };

    connection.close(0u32.into(), b"done");

    true
}
