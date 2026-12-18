use super::*;

pub async fn reconnect_node_usecase() -> UsecaseResult {
    let reconnected = agent::reconnect().await?;
    Ok(reconnected)
}
