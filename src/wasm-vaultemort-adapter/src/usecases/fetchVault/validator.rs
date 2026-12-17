use super::*;

pub struct RawParams {
    pub token: String,
    pub peer_ids_json: String,
}

pub(super) struct Params {
    pub token: String,
    pub member: Member,
    pub peers: Vec<EndpointAddr>,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, WasmError> {
    let member = validation::parse_token(&raw_params.token)?;
    let peers = validation::parse_peer_addrs(&raw_params.peer_ids_json)?;

    Ok(Params {
        token: raw_params.token,
        member,
        peers,
    })
}
