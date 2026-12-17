use std::{collections::BTreeMap, time::Duration};

use iroh::EndpointAddr;
use vaultemort::{
    Member, NetworkConfig, Storage, SyncOptions, UsecaseError, VaultVersion,
    identity::{self, SignatureRecord},
    usecases::{
        generate_member_id::{self, generate_member_id_usecase},
        list_admins::{self, list_admins_usecase},
        list_labels::{self, list_labels_usecase},
        list_members::{self, list_members_usecase},
        list_secrets::{self, VaultSecrets, list_secrets_usecase},
        publish_vault::{self, Operation, Publication, publish_vault_usecase},
        sync_vault::{self, sync_vault_usecase},
        vault_status::{self, ParamError, vault_status_usecase},
    },
};

use crate::utils::wasm_error::WasmError;

pub const SYNC_TIMEOUT: Duration = Duration::from_secs(15);

pub fn parse_token(token: &str) -> Result<Member, WasmError> {
    let member = identity::parse_token(Some(token))
        .map_err(|_| WasmError::Unauthorized("Invalid Vaultemort token.".to_owned()))?;
    Ok(member)
}

pub fn member_id(member: &Member) -> String {
    identity::id(member).to_string()
}

pub fn member_token(member: &Member) -> String {
    identity::token(member)
}

pub fn vault_id(member: &Member) -> String {
    identity::vault_id(member)
}

pub fn sign_for_member(member: &Member, payload: &[u8]) -> SignatureRecord {
    identity::sign_for_member(member, payload)
}

pub async fn sync(replica: &Storage, peers: Vec<EndpointAddr>, token: &str) -> Result<(), WasmError> {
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

    Ok(())
}

pub async fn is_admin(replica: &Storage, token: &str) -> Result<bool, WasmError> {
    let result = vault_status_usecase(vault_status::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await;

    let is_admin = match result {
        Ok(status) => status.is_admin,
        Err(UsecaseError::InvalidParams(ParamError::MissingVault)) => {
            return Err(WasmError::Unauthorized(
                "Vault not found for this token.".to_owned(),
            ));
        }
        Err(error) => return Err(error.into()),
    };

    Ok(is_admin)
}

pub async fn list_admins(replica: &Storage, token: &str) -> Result<Vec<String>, WasmError> {
    let admins = list_admins_usecase(list_admins::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await?;

    Ok(admins)
}

pub async fn list_secrets(replica: &Storage, token: &str) -> Result<VaultSecrets, WasmError> {
    let secrets = list_secrets_usecase(list_secrets::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await?;

    Ok(secrets)
}

pub async fn list_members(
    replica: &Storage,
    token: &str,
) -> Result<Vec<(String, String)>, WasmError> {
    let members = list_members_usecase(list_members::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await?;

    Ok(members)
}

pub async fn list_labels(
    replica: &Storage,
    token: &str,
) -> Result<BTreeMap<String, String>, WasmError> {
    let labels = list_labels_usecase(list_labels::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await?;

    Ok(labels)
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

pub async fn generate_member(
    peers: Vec<EndpointAddr>,
    token: String,
) -> Result<Member, WasmError> {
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
