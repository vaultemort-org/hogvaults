use super::*;

mod when_validating_delete_persistent_node {
    use super::*;

    #[tokio::test]
    async fn it_rejects_unknown_node_and_non_admin_caller() {
        let mut volume = volume();
        create_vault(&volume).await;
        let peer = serve(&mut volume).await;
        let worker = member(&volume).await;
        persistent_node::write(&volume.path, &worker.id, &worker.token).unwrap();

        let non_admin = rejection(
            delete_persistent_node_usecase(RawParams {
                auth: Some(sign_admin_auth(&worker.token, "delete_node", &worker.id)),
                volume_path: volume.path.clone(),
                network: volume.network.clone(),
                agents: volume.agents.clone(),
                member_id: worker.id.clone(),
            })
            .await,
        );
        assert!(matches!(non_admin, ApiError::Unauthorized(_)));

        let unknown = member(&volume).await;
        let missing = rejection(
            delete_persistent_node_usecase(RawParams {
                auth: Some(sign_admin_auth(
                    &volume.root_token,
                    "delete_node",
                    &unknown.id,
                )),
                volume_path: volume.path.clone(),
                network: volume.network.clone(),
                agents: volume.agents.clone(),
                member_id: unknown.id,
            })
            .await,
        );
        assert!(matches!(missing, ApiError::BadRequest(_)));

        stop_agent(peer).await;
    }
}
