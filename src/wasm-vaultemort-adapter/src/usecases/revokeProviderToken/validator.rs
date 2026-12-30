use super::*;

pub struct RawParams {
    pub request_json: String,
    pub send: ExternalHttpSender,
}

pub(super) struct Params {
    pub provider: &'static RotationProvider,
    pub request_json: String,
    pub send: ExternalHttpSender,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, WasmError> {
    let envelope: RawProviderEnvelope = serde_json::from_str(&raw_params.request_json)
        .map_err(|error| WasmError::BadRequest(format!("Invalid revoke token request: {error}")))?;

    let provider = rotation_provider::find(&envelope.provider)?;
    (provider.validate_revoke)(&raw_params.request_json)?;

    Ok(Params {
        provider,
        request_json: raw_params.request_json,
        send: raw_params.send,
    })
}
