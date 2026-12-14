use super::*;

fn raw_params(
    volume: &TestVolume,
    expected_version: VaultVersion,
    operations: Vec<ChangeOperation>,
) -> RawParams {
    RawParams {
        token: Some(volume.root_token.clone()),
        network: volume.network.clone(),
        agents: volume.agents.clone(),
        expected_admins_version: expected_version.admins_version,
        expected_version: expected_version.version,
        operations,
    }
}

fn set(path: &str, value: &str) -> ChangeOperation {
    ChangeOperation::Set {
        path: path.to_owned(),
        value: value.to_owned(),
    }
}

async fn replica_version(volume: &TestVolume) -> VaultVersion {
    vaultemort_adapter::status(&volume.replica, &volume.root_token)
        .await
        .unwrap()
        .unwrap()
        .version
}

const EMPTY_VAULT_VERSION: VaultVersion = VaultVersion {
    admins_version: 0,
    version: 0,
};

mod when_the_expected_version_is_current {
    use super::*;

    #[tokio::test]
    async fn it_applies_the_changes_and_a_peer_confirms_them() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let worker = member(&volume).await;
        let loaded = replica_version(&volume).await;

        let response = publish_changes_usecase(raw_params(
            &volume,
            loaded,
            vec![
                set("/app/NEW", "new"),
                ChangeOperation::Delete {
                    path: "/app/SEED".to_owned(),
                },
                ChangeOperation::AddMember {
                    path: "/app/".to_owned(),
                    id: worker.id.clone(),
                },
            ],
        ))
        .await
        .unwrap();

        let received = vault::read(&peer.replica, &volume.root_token)
            .await
            .unwrap();
        stop_agent(peer).await;
        assert!(response.version > loaded.version);
        assert_eq!(received.version.version, response.version);
        assert_eq!(received.secrets["/app/NEW"], "new");
        assert!(!received.secrets.contains_key("/app/SEED"));
        assert_eq!(received.members["/app/"], vec![worker.id]);
    }
}

mod when_the_vault_changed_since_the_expected_version {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_stale_and_keeps_the_vault() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;

        let result = publish_changes_usecase(raw_params(
            &volume,
            EMPTY_VAULT_VERSION,
            vec![set("/app/A", "1")],
        ))
        .await;

        let served = vault::read(&peer.replica, &volume.root_token)
            .await
            .unwrap();
        stop_agent(peer).await;
        assert!(matches!(result, Err(ApiError::StaleVault)));
        assert!(!served.secrets.contains_key("/app/A"));
    }
}

mod when_no_peer_is_reachable {
    use super::*;

    #[tokio::test]
    async fn it_fails() {
        let volume = volume();
        let publication = create_vault(&volume).await;

        let result = publish_changes_usecase(raw_params(
            &volume,
            publication.vault_version(),
            vec![set("/app/A", "1")],
        ))
        .await;

        assert!(matches!(result, Err(ApiError::Internal(_))));
    }
}

mod when_the_request_is_rejected {
    use super::*;

    #[tokio::test]
    async fn it_publishes_nothing() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let member = member(&volume).await;
        let loaded = replica_version(&volume).await;
        let mut raw_params = raw_params(&volume, loaded, vec![set("/app/A", "1")]);
        raw_params.token = Some(member.token);

        let result = publish_changes_usecase(raw_params).await;

        let served = vaultemort_adapter::status(&peer.replica, &volume.root_token)
            .await
            .unwrap()
            .unwrap();
        stop_agent(peer).await;
        assert!(matches!(result, Err(ApiError::Unauthorized(_))));
        assert_eq!(served.version, loaded);
    }
}
