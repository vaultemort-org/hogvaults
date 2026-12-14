use super::*;

pub async fn sync_to_memory(network: NetworkConfig, token: &str) -> Result<Storage, ApiError> {
    let replica = Storage::memory();

    vaultemort_adapter::sync(&replica, network, token.to_owned()).await?;

    Ok(replica)
}

pub async fn require_admin(
    replica: &Storage,
    sync_token: &str,
    signer: &str,
) -> Result<(), ApiError> {
    let admins = vaultemort_adapter::admins(replica, sync_token).await?;

    if !admins.iter().any(|admin| admin == signer) {
        return Err(ApiError::Unauthorized(
            "Admin signature is required.".to_owned(),
        ));
    }

    Ok(())
}
