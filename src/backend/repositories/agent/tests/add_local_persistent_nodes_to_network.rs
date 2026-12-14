use super::*;

mod when_adding_local_persistent_nodes {
    use super::*;

    #[tokio::test]
    async fn it_adds_only_running_agents_from_the_same_vault() {
        let volume = volume();
        let node = member(&volume).await;
        let storage = persistent_node::vault_storage(&volume.path, &node.id);
        start(
            &volume.agents,
            &node.id,
            node.token.clone(),
            storage,
            volume.network.clone(),
        )
        .await;
        let expected = wait_for_agent_address(&volume.agents, &node.token).await;

        let other_volume = super::volume();
        let other_node = member(&other_volume).await;
        let other_storage = persistent_node::vault_storage(&other_volume.path, &other_node.id);
        start(
            &volume.agents,
            &other_node.id,
            other_node.token.clone(),
            other_storage,
            other_volume.network.clone(),
        )
        .await;
        wait_for_agent_address(&volume.agents, &other_node.token).await;

        let topic = validation::token_topic(&volume.root_token);
        let network =
            add_local_persistent_nodes_to_network(offline_network(), &volume.agents, topic).await;

        assert_eq!(network.peers.len(), 1);
        assert_eq!(network.peers[0].id, expected.id);

        stop_all(&volume.agents).await;
    }
}
