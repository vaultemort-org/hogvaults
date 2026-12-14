use std::sync::Arc;

use iroh::{EndpointAddr, SecretKey};
use tokio_util::sync::CancellationToken;
use vaultemort::{
    NetworkConfig, Storage, SyncOptions, UsecaseError,
    identity::{self, SignatureRecord},
    usecases::{
        list_admins::{self, list_admins_usecase},
        start_agent::{self, SyncMode, start_agent_usecase},
        sync_vault::{self, AgentEvent, sync_vault_usecase},
        vault_status::ParamError,
    },
};

use crate::utils::api_error::{ApiError, InternalError};

pub enum AgentExit {
    Stopped,
    Retry,
}

pub fn member_id(token: &str) -> Result<String, ApiError> {
    let member = identity::parse_token(Some(token))
        .map_err(|_| ApiError::BadRequest("Invalid Vaultemort token.".to_owned()))?;

    let id = identity::id(&member).to_string();
    Ok(id)
}

pub fn vault_id(token: &str) -> Result<String, ApiError> {
    let member = identity::parse_token(Some(token))
        .map_err(|_| ApiError::Unauthorized("Invalid vault identity.".to_owned()))?;

    let id = identity::vault_id(&member);
    Ok(id)
}

pub fn verify_signature(
    signer_id: &str,
    signature: String,
    payload: &[u8],
) -> Result<(), ApiError> {
    let signer = identity::parse_id(signer_id)
        .map_err(|_| ApiError::Unauthorized("Invalid signer ID.".to_owned()))?;
    let record = SignatureRecord { signer, signature };

    identity::verify_signature(&record, payload)
        .map_err(|_| ApiError::Unauthorized("Invalid admin signature.".to_owned()))?;

    Ok(())
}

pub fn ephemeral_sync_token(root: &str, peers: &[String], topic: &str) -> String {
    let secret_bytes = SecretKey::generate().to_bytes();
    let mut secret_hex = String::with_capacity(64);
    for byte in secret_bytes {
        secret_hex.push_str(&format!("{byte:02x}"));
    }

    let mut parts = Vec::with_capacity(peers.len() + 3);
    parts.push(root);
    for peer in peers {
        parts.push(peer.as_str());
    }
    parts.push(topic);
    parts.push(&secret_hex);

    parts.join(".")
}

pub async fn admins(replica: &Storage, token: &str) -> Result<Vec<String>, ApiError> {
    let result = list_admins_usecase(list_admins::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await;

    let admins = match result {
        Ok(admins) => admins,
        Err(UsecaseError::InvalidParams(ParamError::MissingVault)) => Vec::new(),
        Err(error) => return Err(error.into()),
    };

    Ok(admins)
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
