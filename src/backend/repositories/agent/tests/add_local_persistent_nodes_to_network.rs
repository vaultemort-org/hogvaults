use super::*;

mod when_peers_are_already_configured {
    use super::*;

    #[tokio::test]
    async fn it_keeps_existing_peers_before_local_nodes() {
        let volume = volume();
        let first = seeded_peer(&volume).await;
        let second = seeded_peer(&volume).await;
        let node = member(&volume).await;
        start(
            &volume.agents,
            &node.id,
            node.token.clone(),
            Storage::memory(),
            volume.network.clone(),
        )
        .await;
        let local = wait_for_agent_address(&volume.agents, &node.token).await;
        let mut network = volume.network.clone();
        network.peers = vec![first.address.clone(), second.address.clone()];

        let network =
            add_local_persistent_nodes_to_network(network, &volume.agents, &volume.root_token)
                .await;

        stop_all(&volume.agents).await;
        let expected = vec![first.address.clone(), second.address.clone(), local];
        stop_agent(first).await;
        stop_agent(second).await;
        assert_eq!(network.peers, expected);
    }
}

mod when_nodes_belong_to_different_vaults {
    use super::*;

    #[tokio::test]
    async fn it_returns_listening_nodes_of_the_token_vault_only() {
        let volume = volume();
        let own = member(&volume).await;
        let stranger_volume = crate::utils::test_support::volume();
        let stranger = member(&stranger_volume).await;
        start(
            &volume.agents,
            &own.id,
            own.token.clone(),
            Storage::memory(),
            volume.network.clone(),
        )
        .await;
        start(
            &volume.agents,
            &stranger.id,
            stranger.token.clone(),
            Storage::memory(),
            volume.network.clone(),
        )
        .await;
        wait_for_agent_address(&volume.agents, &stranger.token).await;
        let own_address = wait_for_agent_address(&volume.agents, &own.token).await;

        let network = add_local_persistent_nodes_to_network(
            volume.network,
            &volume.agents,
            &volume.root_token,
        )
        .await;

        stop_all(&volume.agents).await;
        assert_eq!(network.peers, vec![own_address]);
    }
}
