use std::{collections::BTreeMap, sync::Arc};

use iroh::{EndpointAddr, EndpointId};
use tokio_util::sync::CancellationToken;
use vaultemort::{
    NetworkConfig, Storage, SyncOptions, UsecaseError, VaultVersion, identity,
    usecases::{
        generate_member_id::{self, generate_member_id_usecase},
        list_labels::{self, list_labels_usecase},
        list_members::{self, list_members_usecase},
        list_secrets::{self, VaultSecrets, list_secrets_usecase},
        publish_vault::{self, Operation, Publication, publish_vault_usecase},
        start_agent::{self, SyncMode, start_agent_usecase},
        sync_vault::{self, AgentEvent, sync_vault_usecase},
        vault_status::{self, ParamError, VaultStatus, vault_status_usecase},
    },
};

use crate::utils::api_error::{ApiError, InternalError};

pub enum AgentExit {
    Stopped,
    Retry,
}

pub struct GeneratedMember {
    pub id: String,
    pub token: String,
}

pub fn member_id(token: &str) -> Result<String, ApiError> {
    let member = identity::parse_token(Some(token))
        .map_err(|_| ApiError::Unauthorized("Invalid Vaultemort token.".to_owned()))?;

    let id = identity::id(&member).to_string();
    Ok(id)
}

pub async fn status(replica: &Storage, token: &str) -> Result<Option<VaultStatus>, ApiError> {
    let result = vault_status_usecase(vault_status::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await;

    let status = match result {
        Ok(status) => Some(status),
        Err(UsecaseError::InvalidParams(ParamError::MissingVault)) => None,
        Err(error) => return Err(error.into()),
    };

    Ok(status)
}

pub async fn secrets(replica: &Storage, token: &str) -> Result<VaultSecrets, ApiError> {
    let secrets = list_secrets_usecase(list_secrets::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await?;

    Ok(secrets)
}

pub async fn members(replica: &Storage, token: &str) -> Result<Vec<(String, String)>, ApiError> {
    let members = list_members_usecase(list_members::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await?;

    Ok(members)
}

pub async fn labels(replica: &Storage, token: &str) -> Result<BTreeMap<String, String>, ApiError> {
    let labels = list_labels_usecase(list_labels::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await?;

    Ok(labels)
}

pub async fn generate_member(
    token: String,
    peer_ids: &[String],
) -> Result<GeneratedMember, ApiError> {
    let mut peers = Vec::with_capacity(peer_ids.len());
    for peer_id in peer_ids {
        let id = peer_id.parse::<EndpointId>().map_err(|error| {
            ApiError::internal(format!("failed to parse peer ID {peer_id}: {error}"))
        })?;
        peers.push(EndpointAddr::new(id));
    }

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

    let id = identity::id(&member).to_string();
    let token = identity::token(&member);

    Ok(GeneratedMember { id, token })
}

pub async fn sync(
    replica: &Storage,
    network: NetworkConfig,
    token: String,
) -> Result<(), ApiError> {
    sync_vault_usecase(sync_vault::RawParams {
        confirm: None,
        storage: replica.clone(),
        sync: sync_options(network, "sync"),
        token: Some(token),
    })
    .await
    .map_err(|error| match error {
        UsecaseError::Failure(source) => ApiError::Internal(InternalError {
            detail: format!("failed to sync vault: {source:#}"),
            message: "No vault peer confirmed the sync. Make sure a vault node is online.",
        }),
        error => error.into(),
    })?;

    Ok(())
}

pub async fn publish(
    replica: &Storage,
    network: NetworkConfig,
    token: String,
    operations: Vec<Operation>,
    expected_version: VaultVersion,
) -> Result<Publication, ApiError> {
    let publication = publish_vault_usecase(publish_vault::RawParams {
        confirm: true,
        storage: replica.clone(),
        sync: sync_options(network, "publication"),
        token: Some(token),
        operations,
        expected_version: Some(expected_version),
    })
    .await?;

    Ok(publication)
}

pub async fn start_agent(
    token: &str,
    replica: &Storage,
    network: &NetworkConfig,
    shutdown: &CancellationToken,
    on_listening: impl Fn(EndpointAddr) + Send + Sync + 'static,
) -> Result<AgentExit, ApiError> {
    let result = start_agent_usecase(start_agent::RawParams {
        token: Some(token.to_owned()),
        storage: replica.clone(),
        sync: SyncOptions {
            network: network.clone(),
            shutdown: shutdown.clone(),
            report: Arc::new(move |event| {
                if let AgentEvent::Listening { address, .. } = event {
                    on_listening(address);
                }
            }),
        },
        mode: SyncMode::Live,
        interval: None,
        path: None,
        command: Vec::new(),
    })
    .await;

    let exit = match result {
        Ok(_) => AgentExit::Stopped,
        Err(UsecaseError::Failure(_) | UsecaseError::InvalidParams(ParamError::AgentRunning)) => {
            AgentExit::Retry
        }
        Err(error) => return Err(error.into()),
    };

    Ok(exit)
}

// support
fn sync_options(network: NetworkConfig, phase: &'static str) -> SyncOptions {
    SyncOptions {
        network,
        shutdown: CancellationToken::new(),
        report: Arc::new(move |event| report_sync(phase, event)),
    }
}

fn report_sync(phase: &str, event: AgentEvent) {
    match event {
        AgentEvent::Listening { address, .. } => {
            eprintln!("hogvaults {phase} started: node={}", address.id)
        }
        AgentEvent::Synced(peer) => eprintln!("hogvaults {phase} synced: peer={peer}"),
        AgentEvent::Verified => eprintln!("hogvaults {phase} verified"),
        AgentEvent::Retry(reason) => eprintln!("hogvaults {phase} retry: {reason}"),
    }
}
