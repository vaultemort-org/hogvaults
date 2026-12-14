use crate::utils::{api_error::ApiError, vaultemort_adapter};

pub fn token(raw_token: Option<String>) -> Result<Option<String>, ApiError> {
    let Some(token) = raw_token else {
        return Ok(None);
    };

    if token.trim().is_empty() {
        return Ok(None);
    }

    vaultemort_adapter::member_id(&token)?;

    Ok(Some(token))
}

pub fn required_token(raw_token: Option<String>) -> Result<String, ApiError> {
    let Some(token) = token(raw_token)? else {
        return Err(ApiError::Unauthorized(
            "Missing Vaultemort token.".to_owned(),
        ));
    };

    Ok(token)
}

// Vaultemort tokens encode root.[peers.]topic.key.
pub fn token_topic(token: &str) -> &str {
    token.rsplit('.').nth(1).unwrap_or_default()
}

pub fn token_peer_ids(token: &str) -> Vec<String> {
    let fields: Vec<&str> = token.split('.').collect();
    if fields.len() < 3 {
        return Vec::new();
    }

    let mut peers = Vec::new();
    for field in &fields[1..fields.len() - 2] {
        peers.push(field.to_string());
    }

    peers
}

pub fn member_id(member_id: &str) -> Result<(), ApiError> {
    let is_hex_node_id = member_id.len() == 64
        && member_id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'));

    if !is_hex_node_id {
        return Err(ApiError::BadRequest("Invalid member node ID.".to_owned()));
    }

    Ok(())
}
