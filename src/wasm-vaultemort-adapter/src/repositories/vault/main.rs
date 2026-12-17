use super::*;

pub async fn sync_to_memory(
    peers: Vec<EndpointAddr>,
    token: &str,
) -> Result<Storage, WasmError> {
    let replica = Storage::memory();

    vaultemort_adapter::sync(&replica, peers, token).await?;

    Ok(replica)
}

pub async fn require_admin(replica: &Storage, token: &str) -> Result<(), WasmError> {
    let admin = vaultemort_adapter::is_admin(replica, token).await?;
    if !admin {
        return Err(WasmError::Unauthorized(
            "Admin token is required.".to_owned(),
        ));
    }

    Ok(())
}

pub async fn read_snapshot(
    replica: &Storage,
    member: &Member,
    token: &str,
) -> Result<VaultSnapshot, WasmError> {
    let is_admin = vaultemort_adapter::is_admin(replica, token).await?;
    let admin_ids = vaultemort_adapter::list_admins(replica, token).await?;
    let secret_list = vaultemort_adapter::list_secrets(replica, token).await?;
    let member_pairs = vaultemort_adapter::list_members(replica, token).await?;
    let labels = if is_admin {
        vaultemort_adapter::list_labels(replica, token).await?
    } else {
        BTreeMap::new()
    };

    let mut secrets = BTreeMap::new();
    for (path, bytes) in secret_list.secrets {
        secrets.insert(path, String::from_utf8_lossy(&bytes).into_owned());
    }

    let mut members: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, id) in member_pairs {
        members.entry(path).or_default().push(id);
    }

    let session_member_id = vaultemort_adapter::member_id(member);
    let root_id = validation::token_root(token).to_owned();

    Ok(VaultSnapshot {
        session_member_id,
        root_id,
        admin_ids,
        is_admin,
        vault_id: secret_list.vault_id,
        admins_version: secret_list.version.admins_version,
        version: secret_list.version.version,
        secrets,
        members,
        labels,
    })
}

pub async fn publish(
    replica: Storage,
    peers: Vec<EndpointAddr>,
    token: String,
    operations: Vec<Operation>,
    expected_version: VaultVersion,
) -> Result<Publication, WasmError> {
    let publication =
        vaultemort_adapter::publish(replica, peers, token, operations, expected_version).await?;

    Ok(publication)
}

pub async fn generate_member(
    peers: Vec<EndpointAddr>,
    token: String,
) -> Result<Member, WasmError> {
    let member = vaultemort_adapter::generate_member(peers, token).await?;
    Ok(member)
}
