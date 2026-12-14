use super::*;

mod when_listing_persistent_nodes {
    use super::*;

    #[tokio::test]
    async fn it_returns_nodes_belonging_to_the_vault() {
        let mut volume = volume();
        create_vault(&volume).await;
        let peer = serve(&mut volume).await;
        let node = member(&volume).await;
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();

        let other_volume = super::volume();
        let other_node = member(&other_volume).await;
        persistent_node::write(&volume.path, &other_node.id, &other_node.token).unwrap();

        let ids = list_persistent_nodes_usecase(RawParams {
            auth: Some(sign_admin_auth(&volume.root_token, "list_nodes", "")),
            volume_path: volume.path.clone(),
            network: volume.network.clone(),
            agents: volume.agents.clone(),
        })
        .await
        .unwrap();

        assert_eq!(ids, vec![node.id]);

        stop_agent(peer).await;
    }
}
