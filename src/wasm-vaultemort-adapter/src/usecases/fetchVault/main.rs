use super::*;

pub async fn fetch_vault_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params)?;

    let snapshot = agent::with_paused(|| async {
        let replica = vault::sync_to_memory(params.peers, &params.token).await?;
        let data = vault::read_snapshot(&replica, &params.token).await?;

        let session_member_id = identity::id(&params.member).to_string();
        let root_id = token::root(&params.token).to_owned();

        let snapshot = VaultSnapshot {
            session_member_id,
            root_id,
            admin_ids: data.admin_ids,
            is_admin: data.is_admin,
            vault_id: data.vault_id,
            admins_version: data.admins_version,
            version: data.version,
            secrets: data.secrets,
            members: data.members,
            metadata: data.metadata,
            encrypted_vault: data.encrypted_vault,
        };

        Ok((snapshot, replica))
    })
    .await?;

    Ok(snapshot)
}
