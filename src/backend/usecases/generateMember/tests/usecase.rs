use super::*;

fn raw_params(volume: &TestVolume, token: &str) -> RawParams {
    RawParams {
        token: Some(token.to_owned()),
        volume_path: volume.path.clone(),
        network: volume.network.clone(),
        agents: volume.agents.clone(),
        persistent: false,
        peer_with_admin: false,
        peer_with_persistent_nodes: false,
    }
}

mod when_called_twice {
    use super::*;

    #[tokio::test]
    async fn it_returns_different_members() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;

        let first = generate_member_usecase(raw_params(&volume, &volume.root_token)).await;
        let second = generate_member_usecase(raw_params(&volume, &volume.root_token)).await;

        stop_agent(peer).await;
        let first = first.unwrap();
        let second = second.unwrap();
        assert_ne!(first.id, second.id);
        assert_ne!(first.token, second.token);
        assert!(validation::token_peer_ids(&first.token).is_empty());
    }
}

mod when_a_persistent_node_is_requested {
    use super::*;

    #[tokio::test]
    async fn it_stores_the_token_on_the_volume_and_starts_the_node() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let mut raw_params = raw_params(&volume, &volume.root_token);
        raw_params.persistent = true;

        let result = generate_member_usecase(raw_params).await;

        stop_agent(peer).await;
        let generated = result.unwrap();
        let is_running = volume.agents.lock().await.contains_key(&generated.id);
        agent::stop_all(&volume.agents).await;
        assert!(generated.persistent);
        assert!(is_running);
        let nodes = persistent_node::list(&volume.path).unwrap();
        assert_eq!(nodes[0].id, generated.id);
        assert_eq!(nodes[0].token, generated.token);
    }
}

mod when_peers_are_requested {
    use super::*;

    #[tokio::test]
    async fn it_adds_the_persistent_nodes_and_keeps_the_root_only_once() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let node = member(&volume).await;
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();
        let mut raw_params = raw_params(&volume, &volume.root_token);
        raw_params.peer_with_admin = true;
        raw_params.peer_with_persistent_nodes = true;

        let result = generate_member_usecase(raw_params).await;

        stop_agent(peer).await;
        let generated = result.unwrap();
        let root = identity::parse_token(Some(&volume.root_token)).unwrap();
        let peer_ids = validation::token_peer_ids(&generated.token);
        assert_eq!(peer_ids, vec![node.id]);
        assert!(
            generated
                .token
                .starts_with(&identity::id(&root).to_string())
        );
    }
}

mod when_the_request_is_rejected {
    use super::*;

    #[tokio::test]
    async fn it_saves_nothing() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let member = member(&volume).await;
        let mut raw_params = raw_params(&volume, &member.token);
        raw_params.persistent = true;

        let result = generate_member_usecase(raw_params).await;

        stop_agent(peer).await;
        assert!(matches!(result, Err(ApiError::Unauthorized(_))));
        assert!(persistent_node::list(&volume.path).unwrap().is_empty());
    }
}

mod when_a_delegated_admin_includes_all_peers {
    use super::*;

    #[tokio::test]
    async fn it_keeps_token_peers_before_the_admin_and_nodes() {
        let mut volume = volume();
        create_vault(&volume).await;
        let admin = delegated_admin(&volume).await;
        let existing = member(&volume).await;
        let node = member(&volume).await;
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();
        let peer = serve(&mut volume).await;
        let (root, rest) = admin.token.split_once('.').unwrap();
        let token = format!("{root}.{}.{rest}", existing.id);
        let mut request = raw_params(&volume, &token);
        request.peer_with_admin = true;
        request.peer_with_persistent_nodes = true;

        let result = generate_member_usecase(request).await;

        stop_agent(peer).await;
        assert_eq!(
            validation::token_peer_ids(&result.unwrap().token),
            vec![existing.id, admin.id, node.id]
        );
    }
}
