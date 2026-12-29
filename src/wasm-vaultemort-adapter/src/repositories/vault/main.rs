use super::*;

pub async fn sync_to_memory(peers: Vec<EndpointAddr>, token: &str) -> Result<Storage, WasmError> {
    let replica = Storage::memory();
    let network = NetworkConfig {
        peers,
        check_timeout: SYNC_TIMEOUT,
        ..NetworkConfig::default()
    };

    sync_vault_usecase(sync_vault::RawParams {
        confirm: None,
        storage: replica.clone(),
        sync: SyncOptions::new(network),
        token: Some(token.to_owned()),
    })
    .await
    .map_err(|error| match error {
        UsecaseError::Failure(_) => WasmError::internal(
            "No vault peer confirmed the sync. Make sure a vault node is online.".to_owned(),
        ),
        other => other.into(),
    })?;

    Ok(replica)
}

pub async fn require_admin(replica: &Storage, token: &str) -> Result<(), WasmError> {
    let admin = fetch_admin_status(replica, token).await?;
    if !admin {
        return Err(WasmError::Unauthorized("Admin token is required.".to_owned()));
    }

    Ok(())
}

pub async fn read_snapshot(replica: &Storage, token: &str) -> Result<VaultData, WasmError> {
    let is_admin = fetch_admin_status(replica, token).await?;

    let admin_ids = list_admins_usecase(list_admins::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await?;

    let secret_list = list_secrets_usecase(list_secrets::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await?;

    let member_pairs = list_members_usecase(list_members::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await?;

    let mut metadata = BTreeMap::new();
    if is_admin {
        metadata = list_metadata_usecase(list_metadata::RawParams {
            storage: replica.clone(),
            sync: SyncOptions::default(),
            token: Some(token.to_owned()),
            prefix: None,
        })
        .await?;
    }

    let encrypted_vault = export_vault_usecase(export_vault::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await?;

    let mut secrets = BTreeMap::new();
    for (path, bytes) in secret_list.secrets {
        secrets.insert(path, String::from_utf8_lossy(&bytes).into_owned());
    }

    let mut members: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, id) in member_pairs {
        members.entry(path).or_default().push(id);
    }

    Ok(VaultData {
        admin_ids,
        is_admin,
        vault_id: secret_list.vault_id,
        admins_version: secret_list.version.admins_version,
        version: secret_list.version.version,
        secrets,
        members,
        metadata,
        encrypted_vault,
    })
}

pub async fn publish(
    replica: Storage,
    peers: Vec<EndpointAddr>,
    token: String,
    operations: Vec<Operation>,
    expected_version: VaultVersion,
) -> Result<Publication, WasmError> {
    let network = NetworkConfig {
        peers,
        check_timeout: SYNC_TIMEOUT,
        ..NetworkConfig::default()
    };

    let publication = publish_vault_usecase(publish_vault::RawParams {
        confirm: true,
        storage: replica,
        sync: SyncOptions::new(network),
        token: Some(token),
        operations,
        expected_version: Some(expected_version),
    })
    .await?;

    Ok(publication)
}

pub async fn generate_member(peers: Vec<EndpointAddr>, token: String) -> Result<Member, WasmError> {
    let network = NetworkConfig {
        peers,
        ..NetworkConfig::default()
    };

    let member = generate_member_id_usecase(generate_member_id::RawParams {
        storage: Storage::memory(),
        sync: SyncOptions::new(network),
        token: Some(token),
        add_to: None,
    })
    .await?;

    Ok(member)
}

// support
async fn fetch_admin_status(replica: &Storage, token: &str) -> Result<bool, WasmError> {
    let result = vault_status_usecase(vault_status::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await;

    let is_admin = match result {
        Ok(status) => status.is_admin,
        Err(UsecaseError::InvalidParams(ParamError::MissingVault)) => {
            return Err(WasmError::Unauthorized("Vault not found for this token.".to_owned()));
        }
        Err(error) => return Err(error.into()),
    };

    Ok(is_admin)
}
