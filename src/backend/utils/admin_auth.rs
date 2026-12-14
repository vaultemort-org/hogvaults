use std::time::{SystemTime, UNIX_EPOCH};

use iroh::SecretKey;
use serde::{Deserialize, Serialize};
use vaultemort::identity::{self, SignatureRecord};

use crate::utils::api_error::ApiError;

const MAX_CLOCK_SKEW_SECS: u64 = 300;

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

pub fn verify(
    raw_header: Option<String>,
    expected_action: &str,
    expected_payload: &str,
) -> Result<VerifiedAdminRequest, ApiError> {
    let Some(raw) = raw_header else {
        return Err(ApiError::Unauthorized(
            "Missing admin authorization.".to_owned(),
        ));
    };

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

    let sync_token = build_ephemeral_token(&request)?;
    let member = identity::parse_token(Some(&sync_token))
        .map_err(|_| ApiError::Unauthorized("Invalid vault identity.".to_owned()))?;
    if identity::vault_id(&member) != request.vault_id {
        return Err(ApiError::Unauthorized(
            "Vault ID does not match topic.".to_owned(),
        ));
    }

    let signer = identity::parse_id(&request.signer)
        .map_err(|_| ApiError::Unauthorized("Invalid signer ID.".to_owned()))?;
    let message = format!(
        "hogvaults:v1:{}:{}:{}:{}",
        request.action, request.vault_id, request.timestamp, request.payload
    );
    let record = SignatureRecord {
        signer,
        signature: request.signature,
    };
    identity::verify_signature(&record, message.as_bytes())
        .map_err(|_| ApiError::Unauthorized("Invalid admin signature.".to_owned()))?;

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

    if now.abs_diff(timestamp) > MAX_CLOCK_SKEW_SECS {
        return Err(ApiError::Unauthorized(
            "Admin authorization has expired.".to_owned(),
        ));
    }

    Ok(())
}

fn build_ephemeral_token(request: &SignedAdminRequest) -> Result<String, ApiError> {
    let ephemeral_key = SecretKey::generate();
    let mut secret_hex = String::with_capacity(64);
    for byte in ephemeral_key.to_bytes() {
        use std::fmt::Write;
        let _ = write!(&mut secret_hex, "{byte:02x}");
    }

    let mut parts = Vec::with_capacity(request.peers.len() + 3);
    parts.push(request.root.as_str());
    for peer in &request.peers {
        parts.push(peer.as_str());
    }
    parts.push(request.topic.as_str());
    parts.push(&secret_hex);

    Ok(parts.join("."))
}
