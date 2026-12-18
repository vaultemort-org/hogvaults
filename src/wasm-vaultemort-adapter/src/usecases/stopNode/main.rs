use super::*;

pub async fn stop_node_usecase() -> UsecaseResult {
    agent::stop().await;

    Ok(())
}
