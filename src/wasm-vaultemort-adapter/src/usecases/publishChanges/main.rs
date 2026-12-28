use super::*;

pub async fn publish_changes_usecase(raw_params: RawParams) -> UsecaseResult {
    let published = agent::with_paused(|| publish_with_sync(raw_params)).await?;
    Ok(published)
}

// support
async fn publish_with_sync(raw_params: RawParams) -> Result<(PublishedVault, Storage), WasmError> {
    let params = parse_params(raw_params).await?;

    let operations = to_operations(params.changes);
    let expected_version = VaultVersion {
        admins_version: params.expected_admins_version,
        version: params.expected_version,
    };
    let replica = params.replica.clone();

    let publication = vault::publish(
        params.replica,
        params.peers,
        params.token,
        operations,
        expected_version,
    )
    .await?;

    let published = PublishedVault {
        vault_id: publication.vault_id,
        admins_version: publication.admins_version,
        version: publication.version,
    };

    Ok((published, replica))
}

fn to_operations(changes: Vec<ChangeOperation>) -> Vec<Operation> {
    let mut operations = Vec::with_capacity(changes.len());
    for change in changes {
        let operation = match change {
            ChangeOperation::Set { path, value } => Operation::Set(path, value),
            ChangeOperation::SetMetadata { key, value } => Operation::SetMetadata(key, value),
            ChangeOperation::RemoveMetadata { key } => Operation::RemoveMetadata(key),
            ChangeOperation::Delete { path } => Operation::Delete(path),
            ChangeOperation::AddMember { path, id } => Operation::AddMember(path, id),
            ChangeOperation::RemoveMember { path, id } => Operation::RemoveMember(path, id),
        };
        operations.push(operation);
    }

    operations
}
