use super::*;

mod when_creating_a_persistent_node {
    use super::*;

    #[tokio::test]
    async fn it_persists_the_node_token_and_starts_an_agent() {
        let mut volume = volume();
        create_vault(&volume).await;
        let peer = serve(&mut volume).await;
        let node = member(&volume).await;

        let created = create_persistent_node_usecase(RawParams {
            auth: Some(sign_admin_auth(&volume.root_token, "create_node", &node.id)),
            volume_path: volume.path.clone(),
            network: volume.network.clone(),
            agents: volume.agents.clone(),
            node_token: node.token.clone(),
        })
        .await
        .unwrap();

        assert_eq!(created.id, node.id);
        assert_eq!(created.persistent_node_ids, vec![node.id.clone()]);
        assert_eq!(
            wait_for_agent_address(&volume.agents, &node.token)
                .await
                .id
                .to_string(),
            node.id
        );

        agent::stop_all(&volume.agents).await;
        stop_agent(peer).await;
    }

    #[tokio::test]
    async fn it_allows_a_root_token_as_a_persistent_node() {
        let mut volume = volume();
        create_vault(&volume).await;
        let peer = serve(&mut volume).await;
        let root_id = vaultemort_adapter::member_id(&volume.root_token).unwrap();

        let created = create_persistent_node_usecase(RawParams {
            auth: Some(sign_admin_auth(&volume.root_token, "create_node", &root_id)),
            volume_path: volume.path.clone(),
            network: volume.network.clone(),
            agents: volume.agents.clone(),
            node_token: volume.root_token.clone(),
        })
        .await
        .unwrap();

        assert_eq!(created.id, root_id);
        assert_eq!(created.persistent_node_ids, vec![root_id]);

        agent::stop_all(&volume.agents).await;
        stop_agent(peer).await;
    }

    #[tokio::test]
    async fn it_allows_a_delegated_admin_token_as_a_persistent_node() {
        let mut volume = volume();
        create_vault(&volume).await;
        let admin = delegated_admin(&volume).await;
        let peer = serve(&mut volume).await;

        let created = create_persistent_node_usecase(RawParams {
            auth: Some(sign_admin_auth(&admin.token, "create_node", &admin.id)),
            volume_path: volume.path.clone(),
            network: volume.network.clone(),
            agents: volume.agents.clone(),
            node_token: admin.token.clone(),
        })
        .await
        .unwrap();

        assert_eq!(created.id, admin.id);
        assert_eq!(created.persistent_node_ids, vec![admin.id]);

        agent::stop_all(&volume.agents).await;
        stop_agent(peer).await;
    }
}
