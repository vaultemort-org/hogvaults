use super::*;

pub async fn sync_to_memory(network: NetworkConfig, token: &str) -> Result<Storage, ApiError> {
    let replica = Storage::memory();

    sync_vault_usecase(sync_vault::RawParams {
        confirm: None,
        storage: replica.clone(),
        sync: SyncOptions {
            network,
            shutdown: CancellationToken::new(),
            report: Arc::new(report_sync),
        },
        token: Some(token.to_owned()),
    })
    .await
    .map_err(|error| match error {
        UsecaseError::Failure(source) => ApiError::Internal(InternalError {
            detail: format!("failed to sync vault: {source:#}"),
            message: "No vault peer confirmed the sync. Make sure a vault node is online.",
        }),
        error => error.into(),
    })?;

    Ok(replica)
}

pub async fn admins(replica: &Storage, token: &str) -> Result<Vec<String>, ApiError> {
    let result = list_admins_usecase(list_admins::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await;

    let admins = match result {
        Ok(admins) => admins,
        Err(UsecaseError::InvalidParams(ParamError::MissingVault)) => Vec::new(),
        Err(error) => return Err(error.into()),
    };

    Ok(admins)
}

pub async fn require_admin(
    replica: &Storage,
    sync_token: &str,
    signer: &str,
) -> Result<(), ApiError> {
    let admin_ids = admins(replica, sync_token).await?;

    if !admin_ids.iter().any(|admin| admin == signer) {
        return Err(ApiError::Unauthorized(
            "Admin signature is required.".to_owned(),
        ));
    }

    Ok(())
}

// support
fn report_sync(event: AgentEvent) {
    match event {
        AgentEvent::Listening { address, .. } => {
            eprintln!("hogvaults sync started: node={}", address.id)
        }
        AgentEvent::Synced(peer) => eprintln!("hogvaults sync synced: peer={peer}"),
        AgentEvent::Verified => eprintln!("hogvaults sync verified"),
        AgentEvent::Retry(reason) => eprintln!("hogvaults sync retry: {reason}"),
    }
}
