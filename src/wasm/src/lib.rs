use std::{collections::BTreeMap, time::Duration};

use iroh::{Endpoint, EndpointAddr, EndpointId, endpoint::presets};
use n0_future::{BufferedStreamExt, StreamExt, stream, time};
use serde::{Deserialize, Serialize};
use vaultemort::{
    NetworkConfig, PublishError, Storage, SyncOptions, UsecaseError, VaultVersion, identity,
    usecases::{
        generate_member_id::{self, generate_member_id_usecase},
        list_admins::{self, list_admins_usecase},
        list_labels::{self, list_labels_usecase},
        list_members::{self, list_members_usecase},
        list_secrets::{self, list_secrets_usecase},
        publish_vault::{self, Operation, publish_vault_usecase},
        sync_vault::{self, sync_vault_usecase},
        vault_status::{self, ParamError, vault_status_usecase},
    },
};
use wasm_bindgen::prelude::*;
use web_time::{SystemTime, UNIX_EPOCH};

const SYNC_TIMEOUT: Duration = Duration::from_secs(15);
const NODE_STATUS_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_CONCURRENT_STATUS_CHECKS: usize = 6;

#[derive(Serialize)]
struct WasmError {
    status: u16,
    code: &'static str,
    message: String,
}

#[derive(Serialize)]
struct VaultSnapshot {
    session_member_id: String,
    root_id: String,
    admin_ids: Vec<String>,
    is_admin: bool,
    vault_id: String,
    admins_version: u64,
    version: u64,
    secrets: BTreeMap<String, String>,
    members: BTreeMap<String, Vec<String>>,
    labels: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct PublishedVault {
    vault_id: String,
    admins_version: u64,
    version: u64,
}

#[derive(Serialize)]
struct GeneratedMember {
    id: String,
    token: String,
}

#[derive(Serialize)]
struct SignedAdminRequest {
    root: String,
    peers: Vec<String>,
    topic: String,
    vault_id: String,
    action: String,
    payload: String,
    timestamp: u64,
    signer: String,
    signature: String,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ChangeOperation {
    Set { path: String, value: String },
    Delete { path: String },
    SetLabel { id: String, label: String },
    RemoveLabel { id: String },
    AddMember { path: String, id: String },
    RemoveMember { path: String, id: String },
}

#[wasm_bindgen]
pub async fn fetch_vault(token: String, peer_ids_json: String) -> Result<String, JsValue> {
    let result = read_vault_snapshot(token, peer_ids_json).await;
    to_js_json(result)
}

#[wasm_bindgen]
pub async fn publish_changes(
    token: String,
    peer_ids_json: String,
    expected_admins_version: u64,
    expected_version: u64,
    operations_json: String,
) -> Result<String, JsValue> {
    let result = publish_operations(
        token,
        peer_ids_json,
        expected_admins_version,
        expected_version,
        operations_json,
    )
    .await;
    to_js_json(result)
}

#[wasm_bindgen]
pub async fn generate_member(
    token: String,
    peer_with_admin: bool,
    peer_with_persistent_nodes: bool,
    persistent_node_ids_json: String,
) -> Result<String, JsValue> {
    let result = issue_member(
        token,
        peer_with_admin,
        peer_with_persistent_nodes,
        persistent_node_ids_json,
    )
    .await;
    to_js_json(result)
}

#[wasm_bindgen]
pub fn sign_admin_request(
    token: String,
    action: String,
    payload: String,
    extra_peers_json: String,
) -> Result<String, JsValue> {
    let result = build_signed_admin_request(&token, action, payload, &extra_peers_json);
    to_js_json(result)
}

#[wasm_bindgen]
pub fn member_id(token: String) -> Result<String, JsValue> {
    let result = parse_token(&token).map(|member| identity::id(&member).to_string());

    to_js_json(result)
}

#[wasm_bindgen]
pub async fn check_nodes_status(token: String, node_ids_json: String) -> Result<String, JsValue> {
    let result = probe_nodes(token, node_ids_json).await;
    to_js_json(result)
}

// support
async fn read_vault_snapshot(token: String, peer_ids_json: String) -> Result<VaultSnapshot, WasmError> {
    let member = parse_token(&token)?;
    let peers = parse_peer_addrs(&peer_ids_json)?;
    let replica = sync_replica(&token, peers).await?;

    let is_admin = is_vault_admin(&replica, &token).await?;

    let admin_ids = list_admins_usecase(list_admins::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.clone()),
    })
    .await
    .map_err(map_usecase_error)?;

    let secret_list = list_secrets_usecase(list_secrets::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.clone()),
    })
    .await
    .map_err(map_usecase_error)?;

    let member_pairs = list_members_usecase(list_members::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.clone()),
    })
    .await
    .map_err(map_usecase_error)?;

    let labels = if is_admin {
        list_labels_usecase(list_labels::RawParams {
            storage: replica,
            sync: SyncOptions::default(),
            token: Some(token.clone()),
        })
        .await
        .map_err(map_usecase_error)?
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

    let session_member_id = identity::id(&member).to_string();
    let root_id = token_root(&token).to_owned();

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

async fn publish_operations(
    token: String,
    peer_ids_json: String,
    expected_admins_version: u64,
    expected_version: u64,
    operations_json: String,
) -> Result<PublishedVault, WasmError> {
    let _member = parse_token(&token)?;

    let changes: Vec<ChangeOperation> = serde_json::from_str(&operations_json)
        .map_err(|error| bad_request(format!("Invalid operations payload: {error}")))?;
    if changes.is_empty() {
        return Err(bad_request("At least one change is required.".to_owned()));
    }

    let peers = parse_peer_addrs(&peer_ids_json)?;
    let replica = sync_replica(&token, peers.clone()).await?;
    require_admin(&replica, &token).await?;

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
        expected_version: Some(VaultVersion {
            admins_version: expected_admins_version,
            version: expected_version,
        }),
    })
    .await
    .map_err(map_usecase_error)?;

    Ok(PublishedVault {
        vault_id: publication.vault_id,
        admins_version: publication.admins_version,
        version: publication.version,
    })
}

async fn issue_member(
    token: String,
    peer_with_admin: bool,
    peer_with_persistent_nodes: bool,
    persistent_node_ids_json: String,
) -> Result<GeneratedMember, WasmError> {
    let admin = parse_token(&token)?;
    let mut peer_ids = token_peer_ids(&token);

    if peer_with_admin {
        peer_ids.push(identity::id(&admin).to_string());
    }

    if peer_with_persistent_nodes {
        let node_ids: Vec<String> = serde_json::from_str(&persistent_node_ids_json)
            .map_err(|error| bad_request(format!("Invalid persistent node IDs: {error}")))?;
        peer_ids.extend(node_ids);
    }

    let peers = to_endpoint_addrs(&peer_ids)?;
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
    .await
    .map_err(map_usecase_error)?;

    Ok(GeneratedMember {
        id: identity::id(&member).to_string(),
        token: identity::token(&member),
    })
}

fn build_signed_admin_request(
    token: &str,
    action: String,
    payload: String,
    extra_peers_json: &str,
) -> Result<SignedAdminRequest, WasmError> {
    let member = parse_token(token)?;
    let root = token_root(token).to_owned();
    let mut peers = token_peer_ids(token);

    let extra_peers: Vec<String> = serde_json::from_str(extra_peers_json)
        .map_err(|error| bad_request(format!("Invalid peer IDs: {error}")))?;

    for peer_id in extra_peers {
        if !peers.contains(&peer_id) {
            peers.push(peer_id);
        }
    }

    let topic = token_topic(token).to_owned();
    let vault_id = identity::vault_id(&member);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| internal_error(format!("System clock error: {error}")))?
        .as_secs();

    let joined_peers = peers.join(",");
    let message = format!("hogvaults:v1:{action}:{root}:{joined_peers}:{topic}:{vault_id}:{timestamp}:{payload}");
    let record = identity::sign_for_member(&member, message.as_bytes());

    Ok(SignedAdminRequest {
        root,
        peers,
        topic,
        vault_id,
        action,
        payload,
        timestamp,
        signer: record.signer.to_string(),
        signature: record.signature,
    })
}

async fn sync_replica(token: &str, peers: Vec<EndpointAddr>) -> Result<Storage, WasmError> {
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
        UsecaseError::Failure(_) => internal_error(
            "No vault peer confirmed the sync. Make sure a vault node is online.".to_owned(),
        ),
        other => map_usecase_error(other),
    })?;

    Ok(replica)
}

async fn is_vault_admin(replica: &Storage, token: &str) -> Result<bool, WasmError> {
    let result = vault_status_usecase(vault_status::RawParams {
        storage: replica.clone(),
        sync: SyncOptions::default(),
        token: Some(token.to_owned()),
    })
    .await;

    let is_admin = match result {
        Ok(status) => status.is_admin,
        Err(UsecaseError::InvalidParams(ParamError::MissingVault)) => {
            return Err(unauthorized("Vault not found for this token."));
        }
        Err(error) => return Err(map_usecase_error(error)),
    };

    Ok(is_admin)
}

async fn require_admin(replica: &Storage, token: &str) -> Result<(), WasmError> {
    let is_admin = is_vault_admin(replica, token).await?;
    if !is_admin {
        return Err(unauthorized("Admin token is required."));
    }

    Ok(())
}

async fn probe_nodes(
    token: String,
    node_ids_json: String,
) -> Result<BTreeMap<String, bool>, WasmError> {
    let member = parse_token(&token)?;
    let peers = parse_peer_addrs(&node_ids_json)?;

    // Mirrors vaultemort's private confirmation_protocol(); AcceptedRevision never calls remember_peer.
    let vault_id = identity::vault_id(&member);
    let protocol = format!("vaultemort/accepted/1/{vault_id}");

    let endpoint = Endpoint::builder(presets::N0)
        .bind()
        .await
        .map_err(|error| internal_error(format!("Failed to start status endpoint: {error}")))?;

    let statuses: BTreeMap<String, bool> = stream::iter(peers)
        .map(|peer| {
            let endpoint = endpoint.clone();
            let protocol = protocol.clone();
            async move {
                let id = peer.id.to_string();
                let online = is_node_reachable(&endpoint, peer, &protocol).await;
                (id, online)
            }
        })
        .buffered_unordered(MAX_CONCURRENT_STATUS_CHECKS)
        .collect()
        .await;

    endpoint.close().await;

    Ok(statuses)
}

async fn is_node_reachable(endpoint: &Endpoint, peer: EndpointAddr, protocol: &str) -> bool {
    let connect = endpoint.connect(peer, protocol.as_bytes());
    let Ok(Ok(connection)) = time::timeout(NODE_STATUS_TIMEOUT, connect).await else {
        return false;
    };

    connection.close(0u32.into(), b"done");

    true
}

fn parse_token(token: &str) -> Result<vaultemort::Member, WasmError> {
    identity::parse_token(Some(token)).map_err(|_| unauthorized("Invalid Vaultemort token."))
}

fn parse_peer_addrs(peer_ids_json: &str) -> Result<Vec<EndpointAddr>, WasmError> {
    let peer_ids: Vec<String> = serde_json::from_str(peer_ids_json)
        .map_err(|error| bad_request(format!("Invalid peer IDs: {error}")))?;
    to_endpoint_addrs(&peer_ids)
}

fn to_endpoint_addrs(peer_ids: &[String]) -> Result<Vec<EndpointAddr>, WasmError> {
    let mut peers = Vec::with_capacity(peer_ids.len());
    for peer_id in peer_ids {
        let id = peer_id
            .parse::<EndpointId>()
            .map_err(|error| bad_request(format!("Invalid peer ID {peer_id}: {error}")))?;
        peers.push(EndpointAddr::new(id));
    }

    Ok(peers)
}

fn token_root(token: &str) -> &str {
    token.split('.').next().unwrap_or_default()
}

fn token_topic(token: &str) -> &str {
    token.rsplit('.').nth(1).unwrap_or_default()
}

fn token_peer_ids(token: &str) -> Vec<String> {
    let fields: Vec<&str> = token.split('.').collect();
    if fields.len() < 3 {
        return Vec::new();
    }

    fields[1..fields.len() - 2]
        .iter()
        .map(|field| (*field).to_owned())
        .collect()
}

fn map_usecase_error(error: UsecaseError) -> WasmError {
    match error {
        UsecaseError::InvalidParams(other) => bad_request(other.to_string()),
        UsecaseError::Failure(source) => {
            if let Some(PublishError::StaleDraft) = source.downcast_ref::<PublishError>() {
                return WasmError {
                    status: 409,
                    code: "stale_vault",
                    message: "Vault changed on the server while you were editing. Reload the latest version before publishing."
                        .to_owned(),
                };
            }

            if let Some(PublishError::Unconfirmed { .. }) = source.downcast_ref() {
                return internal_error(
                    "No peer confirmed the revision. Reload to check before retrying.".to_owned(),
                );
            }

            internal_error(source.to_string())
        }
    }
}

fn bad_request(message: String) -> WasmError {
    WasmError {
        status: 400,
        code: "bad_request",
        message,
    }
}

fn unauthorized(message: &str) -> WasmError {
    WasmError {
        status: 401,
        code: "unauthorized",
        message: message.to_owned(),
    }
}

fn internal_error(message: String) -> WasmError {
    WasmError {
        status: 500,
        code: "internal_error",
        message,
    }
}

fn to_js_json<T: Serialize>(result: Result<T, WasmError>) -> Result<String, JsValue> {
    match result {
        Ok(value) => serde_json::to_string(&value)
            .map_err(|error| JsValue::from_str(&error.to_string())),
        Err(error) => {
            let encoded = serde_json::to_string(&error).unwrap_or(error.message);
            Err(JsValue::from_str(&encoded))
        }
    }
}
