use vaultemort::identity;

use crate::utils::api_error::ApiError;

// Vaultemort tokens encode root.[peers.]topic.key.
pub fn token_root(token: &str) -> &str {
    token.split('.').next().unwrap_or_default()
}

pub fn token_topic(token: &str) -> &str {
    token.rsplit('.').nth(1).unwrap_or_default()
}

pub fn token_member_id(token: &str) -> Result<String, ApiError> {
    let member = identity::parse_token(Some(token))
        .map_err(|_| ApiError::BadRequest("Invalid Vaultemort token.".to_owned()))?;

    let id = identity::id(&member).to_string();
    Ok(id)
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
