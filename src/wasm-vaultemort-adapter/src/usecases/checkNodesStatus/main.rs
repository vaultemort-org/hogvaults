use super::*;

pub async fn check_nodes_status_usecase(raw_params: RawParams) -> UsecaseResult {
    let params = parse_params(raw_params).await?;

    let vault_id = vaultemort_adapter::vault_id(&params.member);
    let statuses = node::probe_status(&vault_id, params.peers).await?;
    Ok(statuses)
}
