use super::*;

fn raw_params(volume: &TestVolume, token: Option<&str>) -> RawParams {
    RawParams {
        token: token.map(str::to_owned),
        volume_path: volume.path.clone(),
        network: volume.network.clone(),
        agents: volume.agents.clone(),
        persistent: false,
        peer_with_admin: false,
        peer_with_persistent_nodes: false,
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
        create_vault(&volume).await;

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

mod when_no_peers_are_requested {
    use super::*;

    #[tokio::test]
    async fn it_keeps_both_flags_off() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;

        let result = parse_params(raw_params(&volume, Some(&volume.root_token))).await;

        stop_agent(peer).await;
        let params = result.unwrap();
        assert!(!params.peer_with_admin);
        assert!(!params.peer_with_persistent_nodes);
    }
}

mod when_the_admin_and_persistent_nodes_are_requested_as_peers {
    use super::*;

    #[tokio::test]
    async fn it_keeps_both_flags_on() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let node = member(&volume).await;
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();
        let mut raw_params = raw_params(&volume, Some(&volume.root_token));
        raw_params.peer_with_admin = true;
        raw_params.peer_with_persistent_nodes = true;

        let result = parse_params(raw_params).await;

        stop_agent(peer).await;
        let params = result.unwrap();
        assert!(params.peer_with_admin);
        assert!(params.peer_with_persistent_nodes);
    }
}
