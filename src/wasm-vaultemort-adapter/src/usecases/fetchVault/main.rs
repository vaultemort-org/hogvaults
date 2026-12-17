use super::*;

pub async fn fetch_vault_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    let replica = vault::sync_to_memory(params.peers, &params.token).await?;
    let snapshot = vault::read_snapshot(&replica, &params.member, &params.token).await?;
    Ok(snapshot)
}
