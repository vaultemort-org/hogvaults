use super::*;

fn raw_params(volume: &TestVolume, token: Option<&str>) -> RawParams {
    RawParams {
        token: token.map(str::to_owned),
        volume_path: volume.path.clone(),
        network: volume.network.clone(),
        agents: volume.agents.clone(),
    }
}

mod when_the_token_is_missing {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_unauthorized() {
        let volume = volume();

        let result = parse_params(raw_params(&volume, None)).await;

        assert_eq!(
            rejection(result),
            ApiError::Unauthorized("Missing Vaultemort token.".to_owned())
        );
    }
}

mod when_the_token_is_malformed {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_unauthorized() {
        let volume = volume();

        let result = parse_params(raw_params(&volume, Some("bad"))).await;

        assert_eq!(
            rejection(result),
            ApiError::Unauthorized("Invalid Vaultemort token.".to_owned())
        );
    }
}

mod when_no_peer_is_reachable {
    use super::*;

    #[tokio::test]
    async fn it_fails() {
        let volume = volume();

        let result = parse_params(raw_params(&volume, Some(&volume.root_token))).await;

        assert!(matches!(result, Err(ApiError::Internal(_))));
    }
}

mod when_the_token_belongs_to_a_member {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_unauthorized() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let member = member(&volume).await;

        let result = parse_params(raw_params(&volume, Some(&member.token))).await;

        stop_agent(peer).await;
        assert_eq!(
            rejection(result),
            ApiError::Unauthorized("Admin token is required.".to_owned())
        );
    }
}

mod when_a_persistent_node_of_the_vault_runs_on_this_server {
    use super::*;

    #[tokio::test]
    async fn it_syncs_the_replica_from_that_node() {
        let volume = volume();
        create_vault(&volume).await;
        let node = member(&volume).await;
        agent::start(
            &volume.agents,
            &node.id,
            node.token.clone(),
            volume.replica.clone(),
            volume.network.clone(),
        )
        .await;
        wait_for_agent_address(&volume.agents, &node.token).await;

        let result = parse_params(raw_params(&volume, Some(&volume.root_token))).await;

        agent::stop_all(&volume.agents).await;
        let params = result.unwrap();
        assert_eq!(params.token, volume.root_token);
        assert_eq!(params.volume_path, volume.path);
        let vault = vault::read(&params.replica, &params.token).await.unwrap();
        assert_eq!(vault.secrets["/app/SEED"], "seed");
    }
}
