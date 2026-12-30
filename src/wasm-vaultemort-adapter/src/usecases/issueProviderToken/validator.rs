use super::*;

pub struct RawParams {
    pub request_json: String,
    pub send: ExternalHttpSender,
}

pub(super) struct Params {
    pub request: DeployTokenParams,
    pub send: ExternalHttpSender,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, WasmError> {
    let raw: RawIssueRequest = serde_json::from_str(&raw_params.request_json)
        .map_err(|error| WasmError::BadRequest(format!("Invalid issue token request: {error}")))?;

    validation::require_rotation_provider(&raw.provider)?;
    validation::require_non_blank(&raw.credential, "Fly.io maintenance token is required.")?;
    validation::require_non_blank(&raw.app, "Fly.io app name is required.")?;
    validation::require_non_blank(&raw.name, "Token name is required.")?;

    if raw.expiry_hours == Some(0) {
        return Err(WasmError::BadRequest(
            "Expiry hours must be greater than zero.".to_owned(),
        ));
    }

    let request = DeployTokenParams {
        credential: raw.credential,
        app: raw.app,
        name: raw.name,
        expiry_hours: raw.expiry_hours,
    };

    Ok(Params {
        request,
        send: raw_params.send,
    })
}
