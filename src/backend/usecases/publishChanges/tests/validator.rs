use super::*;

fn raw_params(
    volume: &TestVolume,
    token: Option<&str>,
    operations: Vec<ChangeOperation>,
) -> RawParams {
    RawParams {
        token: token.map(str::to_owned),
        network: volume.network.clone(),
        agents: volume.agents.clone(),
        expected_admins_version: 3,
        expected_version: 7,
        operations,
    }
}

fn set(path: &str, value: &str) -> ChangeOperation {
    ChangeOperation::Set {
        path: path.to_owned(),
        value: value.to_owned(),
    }
}

mod when_the_token_is_missing {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_unauthorized() {
        let volume = volume();
        create_vault(&volume).await;

        let result = parse_params(raw_params(&volume, None, vec![set("/app/A", "1")])).await;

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
        create_vault(&volume).await;

        let result = parse_params(raw_params(&volume, Some("bad"), vec![set("/app/A", "1")])).await;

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

        let result = parse_params(raw_params(
            &volume,
            Some(&volume.root_token),
            vec![set("/app/A", "1")],
        ))
        .await;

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

        let result = parse_params(raw_params(
            &volume,
            Some(&member.token),
            vec![set("/app/A", "1")],
        ))
        .await;

        stop_agent(peer).await;
        assert_eq!(
            rejection(result),
            ApiError::Unauthorized("Admin token is required.".to_owned())
        );
    }
}

mod when_no_changes_are_queued {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_bad_request() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;

        let result = parse_params(raw_params(&volume, Some(&volume.root_token), vec![])).await;

        stop_agent(peer).await;
        assert_eq!(
            rejection(result),
            ApiError::BadRequest("At least one queued change is required.".to_owned())
        );
    }
}

mod when_a_secret_value_spans_multiple_lines {
    use super::*;

    #[tokio::test]
    async fn it_rejects_a_line_feed_as_bad_request() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;

        let result = parse_params(raw_params(
            &volume,
            Some(&volume.root_token),
            vec![set("/app/A", "line1\nline2")],
        ))
        .await;

        stop_agent(peer).await;
        assert_eq!(
            rejection(result),
            ApiError::BadRequest("Multiline secret values are not supported.".to_owned())
        );
    }

    #[tokio::test]
    async fn it_rejects_a_carriage_return_as_bad_request() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;

        let result = parse_params(raw_params(
            &volume,
            Some(&volume.root_token),
            vec![set("/app/A", "line1\rline2")],
        ))
        .await;

        stop_agent(peer).await;
        assert_eq!(
            rejection(result),
            ApiError::BadRequest("Multiline secret values are not supported.".to_owned())
        );
    }
}

mod when_the_request_is_valid {
    use super::*;

    #[tokio::test]
    async fn it_keeps_the_changes_and_versions_unchanged() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let first = member(&volume).await;
        let second = member(&volume).await;
        let changes = vec![
            set("/app/A", "1"),
            ChangeOperation::Delete {
                path: "/app/B".to_owned(),
            },
            ChangeOperation::AddMember {
                path: "/app/".to_owned(),
                id: first.id.clone(),
            },
            ChangeOperation::RemoveMember {
                path: "/prod/".to_owned(),
                id: second.id.clone(),
            },
        ];

        let result = parse_params(raw_params(&volume, Some(&volume.root_token), changes)).await;

        stop_agent(peer).await;
        let params = result.unwrap();
        assert_eq!(params.token, volume.root_token);
        assert_eq!(params.network.peers, volume.network.peers);
        let status = vaultemort_adapter::status(&params.replica, &params.token)
            .await
            .unwrap();
        assert!(status.is_some_and(|vault| vault.is_admin));
        assert_eq!(params.expected_admins_version, 3);
        assert_eq!(params.expected_version, 7);
        let [
            ChangeOperation::Set { path, value },
            ChangeOperation::Delete { path: deleted_path },
            ChangeOperation::AddMember {
                path: added_path,
                id: added_id,
            },
            ChangeOperation::RemoveMember {
                path: removed_path,
                id: removed_id,
            },
        ] = params.operations.as_slice()
        else {
            panic!("expected changes in request order");
        };
        assert_eq!(path, "/app/A");
        assert_eq!(value, "1");
        assert_eq!(deleted_path, "/app/B");
        assert_eq!(added_path, "/app/");
        assert_eq!(added_id, &first.id);
        assert_eq!(removed_path, "/prod/");
        assert_eq!(removed_id, &second.id);
    }
}

mod when_a_change_is_invalid {
    use super::*;

    #[tokio::test]
    async fn it_rejects_invalid_paths_ids_and_labels() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let id = member(&volume).await.id;
        let invalid = [
            set("relative", "value"),
            set("/app/../KEY", "value"),
            ChangeOperation::Delete {
                path: "/app//KEY".to_owned(),
            },
            ChangeOperation::AddMember {
                path: "/app".to_owned(),
                id: id.clone(),
            },
            ChangeOperation::RemoveMember {
                path: "/".to_owned(),
                id: "bad".to_owned(),
            },
            ChangeOperation::SetLabel {
                id: id.clone(),
                label: " ".to_owned(),
            },
            ChangeOperation::SetLabel {
                id,
                label: "é".repeat(81),
            },
            ChangeOperation::RemoveLabel {
                id: "bad".to_owned(),
            },
        ];

        let expected = [
            "Invalid secret path.",
            "Invalid secret path.",
            "Invalid secret path.",
            "Invalid member path.",
            "Invalid member node ID.",
            "Labels must contain 1 to 80 characters.",
            "Labels must contain 1 to 80 characters.",
            "Invalid member node ID.",
        ];
        for (change, message) in invalid.into_iter().zip(expected) {
            let result =
                parse_params(raw_params(&volume, Some(&volume.root_token), vec![change])).await;

            assert_eq!(rejection(result), ApiError::BadRequest(message.to_owned()));
        }

        stop_agent(peer).await;
    }
}

mod when_the_admin_grant_was_revoked {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_unauthorized() {
        let mut volume = volume();
        create_vault(&volume).await;
        let admin = delegated_admin(&volume).await;
        revoke_admin(&volume, &admin).await;
        let peer = serve(&mut volume).await;

        let result = parse_params(raw_params(
            &volume,
            Some(&admin.token),
            vec![set("/app/A", "1")],
        ))
        .await;

        stop_agent(peer).await;
        assert_eq!(
            rejection(result),
            ApiError::Unauthorized("Admin token is required.".to_owned())
        );
    }
}
