use super::*;

fn raw_params(volume: &TestVolume, token: Option<&str>, member_id: &str) -> RawParams {
    RawParams {
        token: token.map(str::to_owned),
        volume_path: volume.path.clone(),
        network: volume.network.clone(),
        agents: volume.agents.clone(),
        member_id: member_id.to_owned(),
    }
}

mod when_the_token_is_missing {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_unauthorized() {
        let volume = volume();
        let node = member(&volume).await;

        let result = parse_params(raw_params(&volume, None, &node.id)).await;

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
        let node = member(&volume).await;

        let result = parse_params(raw_params(&volume, Some("bad"), &node.id)).await;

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
        let node = member(&volume).await;
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();

        let result = parse_params(raw_params(&volume, Some(&volume.root_token), &node.id)).await;

        assert!(matches!(result, Err(ApiError::Internal(_))));
    }
}

mod when_the_token_belongs_to_a_member {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_unauthorized() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let node = member(&volume).await;
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();

        let result = parse_params(raw_params(&volume, Some(&node.token), &node.id)).await;

        stop_agent(peer).await;
        assert_eq!(
            rejection(result),
            ApiError::Unauthorized("Admin token is required.".to_owned())
        );
    }
}

mod when_the_member_id_is_invalid {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_bad_request() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;

        let result = parse_params(raw_params(&volume, Some(&volume.root_token), "bad")).await;

        stop_agent(peer).await;
        assert_eq!(
            rejection(result),
            ApiError::BadRequest("Invalid member node ID.".to_owned())
        );
    }
}

mod when_the_node_is_not_on_this_server {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_bad_request() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let node = member(&volume).await;

        let result = parse_params(raw_params(&volume, Some(&volume.root_token), &node.id)).await;

        stop_agent(peer).await;
        assert_eq!(
            rejection(result),
            ApiError::BadRequest("Unknown persistent node.".to_owned())
        );
    }
}

mod when_the_node_belongs_to_another_vault {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_bad_request() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let stranger_volume = crate::utils::test_support::volume();
        let stranger = member(&stranger_volume).await;
        persistent_node::write(&volume.path, &stranger.id, &stranger.token).unwrap();

        let result =
            parse_params(raw_params(&volume, Some(&volume.root_token), &stranger.id)).await;

        stop_agent(peer).await;
        assert_eq!(
            rejection(result),
            ApiError::BadRequest("Unknown persistent node.".to_owned())
        );
    }
}

mod when_the_node_has_a_label {
    use super::*;
    use vaultemort::usecases::publish_vault::Operation;

    #[tokio::test]
    async fn it_requires_the_label_to_be_removed_first() {
        let mut volume = volume();
        let node = member(&volume).await;
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();
        seed(
            &volume,
            vec![Operation::SetLabel(node.id.clone(), "Worker".to_owned())],
        )
        .await;
        let peer = serve(&mut volume).await;

        let result = parse_params(raw_params(&volume, Some(&volume.root_token), &node.id)).await;

        stop_agent(peer).await;
        assert_eq!(
            rejection(result),
            ApiError::BadRequest(
                "Remove the node label and publish the change before removing this node."
                    .to_owned()
            )
        );
    }
}

mod when_the_node_belongs_to_the_vault {
    use super::*;

    #[tokio::test]
    async fn it_returns_the_node_id() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let node = member(&volume).await;
        persistent_node::write(&volume.path, &node.id, &node.token).unwrap();

        let result = parse_params(raw_params(&volume, Some(&volume.root_token), &node.id)).await;

        stop_agent(peer).await;
        let params = result.unwrap();
        assert_eq!(params.member_id, node.id);
        assert_eq!(params.volume_path, volume.path);
    }
}
