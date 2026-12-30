use super::*;

pub async fn proxy_external_request_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    let response = external_http::send(&params.request).await?;
    Ok(response)
}
