use super::*;

pub async fn issue_provider_token_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    let issued = fly::create_deploy_token(&params.send, &params.request).await?;
    Ok(issued)
}
