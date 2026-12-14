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
}
