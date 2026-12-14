use super::*;

mod when_validating_auth {
    use super::*;

    #[tokio::test]
    async fn it_rejects_missing_or_non_admin_signatures() {
        let mut volume = volume();
        create_vault(&volume).await;
        let peer = serve(&mut volume).await;
        let worker = member(&volume).await;
        persistent_node::write(&volume.path, &worker.id, &worker.token).unwrap();

        let missing = rejection(
            list_persistent_nodes_usecase(RawParams {
                auth: None,
                volume_path: volume.path.clone(),
                network: volume.network.clone(),
                agents: volume.agents.clone(),
            })
            .await,
        );
        assert!(matches!(missing, ApiError::Unauthorized(_)));

        let non_admin = rejection(
            list_persistent_nodes_usecase(RawParams {
                auth: Some(sign_admin_auth(&worker.token, "list_nodes", "")),
                volume_path: volume.path.clone(),
                network: volume.network.clone(),
                agents: volume.agents.clone(),
            })
            .await,
        );
        assert!(matches!(non_admin, ApiError::Unauthorized(_)));

        stop_agent(peer).await;
    }
}
