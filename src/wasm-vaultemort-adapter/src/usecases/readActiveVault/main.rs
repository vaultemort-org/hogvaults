use super::*;

pub async fn read_active_vault_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params)?;

    let Some(replica) = agent::read_active(&params.token).await else {
        return Err(WasmError::internal("No active session node is running.".to_owned()));
    };

    let data = vault::read_snapshot(&replica, &params.token).await?;

    let session_member_id = identity::id(&params.member).to_string();
    let root_id = token::root(&params.token).to_owned();

    Ok(ActiveVaultSnapshot {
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
    })
}
