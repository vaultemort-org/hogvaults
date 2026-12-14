use super::*;

pub async fn sync_to_memory(network: NetworkConfig, token: &str) -> Result<Storage, ApiError> {
    let replica = Storage::memory();

    vaultemort_adapter::sync(&replica, network, token.to_owned()).await?;

    Ok(replica)
}

pub async fn require_admin(replica: &Storage, token: &str) -> Result<(), ApiError> {
    let status = vaultemort_adapter::status(replica, token).await?;

    if !status.is_some_and(|vault| vault.is_admin) {
        return Err(ApiError::Unauthorized(
            "Admin token is required.".to_owned(),
        ));
    }

    Ok(())
}

pub async fn read(replica: &Storage, token: &str) -> Result<Vault, ApiError> {
    let secret_list = vaultemort_adapter::secrets(replica, token).await?;
    let member_pairs = vaultemort_adapter::members(replica, token).await?;
    let labels = vaultemort_adapter::labels(replica, token).await?;

    let mut secrets = BTreeMap::new();
    for (path, bytes) in secret_list.secrets {
        secrets.insert(path, String::from_utf8_lossy(&bytes).into_owned());
    }

    let mut members: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, id) in member_pairs {
        members.entry(path).or_default().push(id);
    }

    Ok(Vault {
        vault_id: secret_list.vault_id,
        version: secret_list.version,
        secrets,
        members,
        labels,
    })
}
