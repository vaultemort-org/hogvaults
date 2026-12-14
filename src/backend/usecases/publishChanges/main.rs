use super::*;

pub async fn publish_changes_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    let expected_version = VaultVersion {
        admins_version: params.expected_admins_version,
        version: params.expected_version,
    };
    let operations = build_operations(params.operations);

    let publication = vaultemort_adapter::publish(
        &params.replica,
        params.network,
        params.token,
        operations,
        expected_version,
    )
    .await?;

    Ok(PublishedChangesResponse {
        vault_id: publication.vault_id,
        admins_version: publication.admins_version,
        version: publication.version,
    })
}

// support
fn build_operations(changes: Vec<ChangeOperation>) -> Vec<Operation> {
    let mut operations = Vec::with_capacity(changes.len());
    for change in changes {
        let operation = match change {
            ChangeOperation::Set { path, value } => Operation::Set(path, value),
            ChangeOperation::SetLabel { id, label } => Operation::SetLabel(id, label),
            ChangeOperation::RemoveLabel { id } => Operation::RemoveLabel(id),
            ChangeOperation::Delete { path } => Operation::Delete(path),
            ChangeOperation::AddMember { path, id } => Operation::AddMember(path, id),
            ChangeOperation::RemoveMember { path, id } => Operation::RemoveMember(path, id),
        };
        operations.push(operation);
    }

    operations
}
