use super::*;

pub fn get_member_id_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params)?;

    let id = identity::id(&params.member).to_string();
    Ok(id)
}
