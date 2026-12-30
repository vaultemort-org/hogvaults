use super::*;

pub async fn issue_provider_token_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    let issued = (params.provider.issue)(&params.send, &params.request_json).await?;
    Ok(issued)
}
