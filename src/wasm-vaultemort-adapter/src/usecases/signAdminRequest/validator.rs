use super::*;

pub struct RawParams {
    pub token: String,
    pub action: String,
    pub payload: String,
    pub extra_peers_json: String,
}

pub(super) struct Params {
    pub token: String,
    pub member: Member,
    pub action: String,
    pub payload: String,
    pub extra_peers: Vec<String>,
}

pub(super) fn parse_params(raw_params: RawParams) -> Result<Params, WasmError> {
    let member = validation::parse_token(&raw_params.token)?;
    let extra_peers =
        validation::parse_string_list(&raw_params.extra_peers_json, "Invalid peer IDs")?;

    Ok(Params {
        token: raw_params.token,
        member,
        action: raw_params.action,
        payload: raw_params.payload,
        extra_peers,
    })
}
