use super::*;

fn raw_params(volume: &TestVolume, member_id: &str) -> RawParams {
    RawParams {
        token: Some(volume.root_token.clone()),
        volume_path: volume.path.clone(),
        network: volume.network.clone(),
        agents: volume.agents.clone(),
        member_id: member_id.to_owned(),
    }
}

mod when_the_node_runs_on_this_server {
    use super::*;

    #[tokio::test]
    async fn it_stops_the_node_and_deletes_its_folder() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let node = member(&volume).await;
        let other = member(&volume).await;
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();
        persistent_node::write(&volume.path, &other.id, &other.token).unwrap();
        agent::start(
            &volume.agents,
            &node.id,
            node.token.clone(),
            persistent_node::vault_storage(&volume.path, &node.id),
            volume.network.clone(),
        )
        .await;

        let result = delete_persistent_node_usecase(raw_params(&volume, &node.id)).await;

        stop_agent(peer).await;
        assert_eq!(result.unwrap(), vec![other.id]);
        assert!(volume.agents.lock().await.is_empty());
        assert!(!volume.path.join(&node.id).exists());
    }
}

mod when_the_node_token_cannot_be_read {
    use super::*;

    #[tokio::test]
    async fn it_reports_the_failure_and_keeps_the_node() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let node = member(&volume).await;
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();
        let token = volume.path.join(&node.id).join("token");
        std::fs::write(&token, [0xff]).unwrap();

        let result = delete_persistent_node_usecase(raw_params(&volume, &node.id)).await;

        stop_agent(peer).await;
        assert!(matches!(result, Err(ApiError::Internal(_))));
        assert_eq!(std::fs::read(token).unwrap(), [0xff]);
    }
}
