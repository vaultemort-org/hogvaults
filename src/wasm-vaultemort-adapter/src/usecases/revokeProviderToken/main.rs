use super::*;

pub async fn revoke_provider_token_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    fly::revoke_token(&params.send, &params.request).await?;

    Ok(())
}
