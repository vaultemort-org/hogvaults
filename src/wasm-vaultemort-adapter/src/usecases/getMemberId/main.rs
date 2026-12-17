use super::*;

pub fn get_member_id_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params)?;

    let id = vaultemort_adapter::member_id(&params.member);
    Ok(id)
}
