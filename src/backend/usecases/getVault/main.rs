use super::*;

pub async fn get_vault_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    let vault = vault::read(&params.replica, &params.token).await?;
    let persistent_node_ids = persistent_node::ids_in_vault(&params.volume_path, &params.token)?;

    let session_member_id = vaultemort_adapter::member_id(&params.token)?;

    Ok(VaultResponse {
        session_member_id,
        persistent_node_ids,
        vault_id: vault.vault_id,
        admins_version: vault.version.admins_version,
        version: vault.version.version,
        secrets: vault.secrets,
        members: vault.members,
        labels: vault.labels,
    })
}
