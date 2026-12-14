use super::*;

mod when_multiple_nodes_are_running {
    use super::*;

    #[tokio::test]
    async fn it_removes_every_node() {
        let volume = volume();
        let first = member(&volume).await;
        let second = member(&volume).await;
        for node in [first, second] {
            start(
                &volume.agents,
                &node.id,
                node.token,
                Storage::memory(),
                volume.network.clone(),
            )
            .await;
        }

        stop_all(&volume.agents).await;

        assert!(volume.agents.lock().await.is_empty());
        let network = add_local_persistent_nodes_to_network(
            volume.network,
            &volume.agents,
            &volume.root_token,
        )
        .await;
        assert!(network.peers.is_empty());
    }
}
