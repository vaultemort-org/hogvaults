use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::utils::{api_error::ApiError, validation, vaultemort_adapter};

const MAX_PAST_SKEW_SECS: u64 = 60;
const MAX_FUTURE_SKEW_SECS: u64 = 15;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SignedAdminRequest {
    pub root: String,
    #[serde(default)]
    pub peers: Vec<String>,
    pub topic: String,
    pub vault_id: String,
    pub action: String,
    pub payload: String,
    pub timestamp: u64,
    pub signer: String,
    pub signature: String,
}

pub struct VerifiedAdminRequest {
    pub root: String,
    pub topic: String,
    pub signer: String,
    pub sync_token: String,
}

pub fn signing_message(
    action: &str,
    root: &str,
    peers: &[String],
    topic: &str,
    vault_id: &str,
    timestamp: u64,
    payload: &str,
) -> String {
    let joined_peers = peers.join(",");
    format!("hogvaults:v1:{action}:{root}:{joined_peers}:{topic}:{vault_id}:{timestamp}:{payload}")
}

pub fn verify(
    raw_header: Option<String>,
    expected_action: &str,
    expected_payload: &str,
) -> Result<VerifiedAdminRequest, ApiError> {
    let raw = raw_header.unwrap_or_default();
    if raw.trim().is_empty() {
        return Err(ApiError::Unauthorized(
            "Missing admin authorization.".to_owned(),
        ));
    }

    let request: SignedAdminRequest = serde_json::from_str(&raw)
        .map_err(|_| ApiError::Unauthorized("Invalid admin authorization.".to_owned()))?;

    if request.action != expected_action || request.payload != expected_payload {
        return Err(ApiError::Unauthorized(
            "Admin authorization does not match request.".to_owned(),
        ));
    }

    verify_timestamp(request.timestamp)?;

    for peer in &request.peers {
        if validation::member_id(peer).is_err() {
            return Err(ApiError::Unauthorized(
                "Invalid peer ID in admin authorization.".to_owned(),
            ));
        }
    }

    let sync_token =
        vaultemort_adapter::ephemeral_sync_token(&request.root, &request.peers, &request.topic);
    if vaultemort_adapter::vault_id(&sync_token)? != request.vault_id {
        return Err(ApiError::Unauthorized(
            "Vault ID does not match topic.".to_owned(),
        ));
    }

    let message = signing_message(
        &request.action,
        &request.root,
        &request.peers,
        &request.topic,
        &request.vault_id,
        request.timestamp,
        &request.payload,
    );
    vaultemort_adapter::verify_signature(&request.signer, request.signature, message.as_bytes())?;

    Ok(VerifiedAdminRequest {
        root: request.root,
        topic: request.topic,
        signer: request.signer,
        sync_token,
    })
}

// support
fn verify_timestamp(timestamp: u64) -> Result<(), ApiError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| ApiError::internal(format!("failed to read system clock: {error}")))?
        .as_secs();

    if timestamp > now + MAX_FUTURE_SKEW_SECS || now.saturating_sub(timestamp) > MAX_PAST_SKEW_SECS
    {
        return Err(ApiError::Unauthorized(
            "Admin authorization has expired.".to_owned(),
        ));
    }

    Ok(())
}
