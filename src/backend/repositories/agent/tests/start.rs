use super::*;

mod when_a_peer_serves_the_vault {
    use super::*;

    #[tokio::test]
    async fn it_serves_the_saved_vault_after_restarting_without_the_original_peer() {
        let volume = volume();
        let peer = seeded_peer(&volume).await;
        let node = member(&volume).await;
        let storage = persistent_node::vault_storage(&volume.path, &node.id);
        let mut network = volume.network.clone();
        network.peers = vec![peer.address.clone()];

        start(
            &volume.agents,
            &node.id,
            node.token.clone(),
            storage.clone(),
            network,
        )
        .await;
        time::timeout(Duration::from_secs(10), async {
            while vaultemort_adapter::admins(&storage, &node.token)
                .await
                .unwrap()
                .is_empty()
            {
                time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("the node should store the vault");
        stop_agent(peer).await;

        stop(&volume.agents, &node.id).await;
        start(
            &volume.agents,
            &node.id,
            node.token.clone(),
            persistent_node::vault_storage(&volume.path, &node.id),
            offline_network(),
        )
        .await;
        wait_for_agent_address(&volume.agents, &node.token).await;

        let replica = Storage::memory();
        let mut network = add_local_persistent_nodes_to_network(
            volume.network,
            &volume.agents,
            validation::token_topic(&volume.root_token),
        )
        .await;
        network.check_timeout = Duration::from_secs(10);
        let synced = vaultemort_adapter::sync(&replica, network, volume.root_token.clone()).await;

        stop_all(&volume.agents).await;
        assert_eq!(synced, Ok(()));
        let admins = vaultemort_adapter::admins(&replica, &volume.root_token)
            .await
            .unwrap();
        assert!(!admins.is_empty());
    }
}

mod when_the_node_is_already_running {
    use super::*;

    #[tokio::test]
    async fn it_replaces_it() {
        let volume = volume();
        let node = member(&volume).await;
        let storage = Storage::memory();
        for _ in 0..2 {
            start(
                &volume.agents,
                &node.id,
                node.token.clone(),
                storage.clone(),
                volume.network.clone(),
            )
            .await;
        }

        let running = volume.agents.lock().await.len();

        stop_all(&volume.agents).await;
        assert_eq!(running, 1);
    }
}
