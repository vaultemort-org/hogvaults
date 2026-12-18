use super::*;

pub struct RawParams {
    pub token: String,
}

pub(super) struct Params {
    pub token: String,
    pub member: Member,
}

pub(super) fn parse_params(raw_params: RawParams) -> Result<Params, WasmError> {
    let member = validation::parse_token(&raw_params.token)?;

    Ok(Params {
        token: raw_params.token,
        member,
    })
}
