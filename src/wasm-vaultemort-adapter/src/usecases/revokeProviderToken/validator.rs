use super::*;

pub struct RawParams {
    pub request_json: String,
    pub send: ExternalHttpSender,
}

pub(super) struct Params {
    pub request: RevokeTokenParams,
    pub send: ExternalHttpSender,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, WasmError> {
    let raw: RawRevokeRequest = serde_json::from_str(&raw_params.request_json)
        .map_err(|error| WasmError::BadRequest(format!("Invalid revoke token request: {error}")))?;

    validation::require_rotation_provider(&raw.provider)?;
    validation::require_non_blank(&raw.credential, "Fly.io maintenance token is required.")?;
    validation::require_non_blank(&raw.external_id, "Token ID to revoke is required.")?;

    let request = RevokeTokenParams {
        credential: raw.credential,
        external_id: raw.external_id,
    };

    Ok(Params {
        request,
        send: raw_params.send,
    })
}
