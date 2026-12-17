use super::*;

pub async fn generate_member_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    let member = vault::generate_member(params.peers, params.token).await?;

    let id = vaultemort_adapter::member_id(&member);
    let token = vaultemort_adapter::member_token(&member);

    Ok(GeneratedMember { id, token })
}
