use super::*;

use vaultemort::usecases::publish_vault::Operation;

fn raw_params(volume: &TestVolume, token: &str) -> RawParams {
    RawParams {
        token: Some(token.to_owned()),
        volume_path: volume.path.clone(),
        network: volume.network.clone(),
        agents: volume.agents.clone(),
    }
}

mod when_a_peer_serves_the_vault {
    use super::*;

    #[tokio::test]
    async fn it_returns_secrets_members_labels_and_version() {
        let mut volume = volume();
        let worker = member(&volume).await;
        let publication = seed(
            &volume,
            vec![
                Operation::SetLabel(worker.id.clone(), "Worker".to_owned()),
                Operation::Set("/app/DB_URL".to_owned(), "postgres://db".to_owned()),
                Operation::AddMember("/app/".to_owned(), worker.id.clone()),
            ],
        )
        .await;
        let peer = serve(&mut volume).await;

        let result = get_vault_usecase(raw_params(&volume, &volume.root_token)).await;

        stop_agent(peer).await;
        let response = result.unwrap();
        let admin = vaultemort::identity::parse_token(Some(&volume.root_token)).unwrap();
        assert_eq!(
            response.session_member_id,
            vaultemort::identity::id(&admin).to_string()
        );
        assert_eq!(response.vault_id, publication.vault_id);
        assert_eq!(response.admins_version, publication.admins_version);
        assert_eq!(response.version, publication.version);
        assert_eq!(response.secrets["/app/DB_URL"], "postgres://db");
        assert_eq!(response.members["/app/"], vec![worker.id.clone()]);
        assert_eq!(response.labels[&worker.id], "Worker");
        assert!(response.persistent_node_ids.is_empty());
    }
}

mod when_the_vault_has_persistent_nodes_on_this_server {
    use super::*;

    #[tokio::test]
    async fn it_lists_their_ids() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let node = member(&volume).await;
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();

        let result = get_vault_usecase(raw_params(&volume, &volume.root_token)).await;

        stop_agent(peer).await;
        assert_eq!(result.unwrap().persistent_node_ids, vec![node.id]);
    }
}

mod when_no_peer_is_reachable {
    use super::*;

    #[tokio::test]
    async fn it_fails() {
        let volume = volume();
        create_vault(&volume).await;

        let result = get_vault_usecase(raw_params(&volume, &volume.root_token)).await;

        assert!(matches!(result, Err(ApiError::Internal(_))));
    }
}

mod when_the_token_belongs_to_a_member {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_unauthorized_after_syncing() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let member = member(&volume).await;

        let result = get_vault_usecase(raw_params(&volume, &member.token)).await;

        stop_agent(peer).await;
        assert_eq!(
            rejection(result),
            ApiError::Unauthorized("Admin token is required.".to_owned())
        );
    }
}
