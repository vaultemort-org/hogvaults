use super::*;

mod when_deleting_a_persistent_node {
    use super::*;

    #[tokio::test]
    async fn it_stops_the_agent_and_deletes_the_node_directory() {
        let mut volume = volume();
        create_vault(&volume).await;
        let peer = serve(&mut volume).await;
        let node = member(&volume).await;
        let storage = persistent_node::vault_storage(&volume.path, &node.id);
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();
        agent::start(
            &volume.agents,
            &node.id,
            node.token.clone(),
            storage,
            volume.network.clone(),
        )
        .await;
        wait_for_agent_address(&volume.agents, &node.token).await;

        let remaining = delete_persistent_node_usecase(RawParams {
            auth: Some(sign_admin_auth(&volume.root_token, "delete_node", &node.id)),
            volume_path: volume.path.clone(),
            network: volume.network.clone(),
            agents: volume.agents.clone(),
            member_id: node.id.clone(),
        })
        .await
        .unwrap();

        assert!(remaining.is_empty());
        assert!(!volume.path.join(&node.id).exists());

        stop_agent(peer).await;
    }
}
