use super::*;

mod when_validating_create_persistent_node {
    use super::*;

    #[tokio::test]
    async fn it_rejects_a_node_token_from_another_vault() {
        let mut volume = volume();
        create_vault(&volume).await;
        let peer = serve(&mut volume).await;

        let other_volume = super::volume();
        let other_node = member(&other_volume).await;

        let error = rejection(
            create_persistent_node_usecase(RawParams {
                auth: Some(sign_admin_auth(
                    &volume.root_token,
                    "create_node",
                    &other_node.id,
                )),
                volume_path: volume.path.clone(),
                network: volume.network.clone(),
                agents: volume.agents.clone(),
                node_token: other_node.token,
            })
            .await,
        );

        assert!(matches!(error, ApiError::BadRequest(_)));

        stop_agent(peer).await;
    }

    #[tokio::test]
    async fn it_rejects_an_admin_token_or_existing_node() {
        let mut volume = volume();
        create_vault(&volume).await;
        let peer = serve(&mut volume).await;
        let root_id = vaultemort_adapter::member_id(&volume.root_token).unwrap();

        let admin_err = rejection(
            create_persistent_node_usecase(RawParams {
                auth: Some(sign_admin_auth(&volume.root_token, "create_node", &root_id)),
                volume_path: volume.path.clone(),
                network: volume.network.clone(),
                agents: volume.agents.clone(),
                node_token: volume.root_token.clone(),
            })
            .await,
        );
        assert!(matches!(admin_err, ApiError::BadRequest(_)));

        let node = member(&volume).await;
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();
        let duplicate_err = rejection(
            create_persistent_node_usecase(RawParams {
                auth: Some(sign_admin_auth(&volume.root_token, "create_node", &node.id)),
                volume_path: volume.path.clone(),
                network: volume.network.clone(),
                agents: volume.agents.clone(),
                node_token: node.token,
            })
            .await,
        );
        assert!(matches!(duplicate_err, ApiError::BadRequest(_)));

        stop_agent(peer).await;
    }
}
