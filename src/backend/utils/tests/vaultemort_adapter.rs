use std::time::Duration;

use tokio_util::sync::CancellationToken;
use vaultemort::{Storage, VaultVersion, identity, usecases::publish_vault::Operation};

use crate::{
    repositories::vault,
    utils::{api_error::ApiError, test_support::*, vaultemort_adapter},
};

fn set(path: &str, value: &str) -> Operation {
    Operation::Set(path.to_owned(), value.to_owned())
}

mod status {
    use super::*;

    mod when_the_replica_has_no_vault {
        use super::*;

        #[tokio::test]
        async fn it_returns_none() {
            let volume = volume();

            assert_eq!(
                vaultemort_adapter::status(&volume.replica, &volume.root_token).await,
                Ok(None)
            );
        }
    }

    mod when_the_replica_has_a_vault {
        use super::*;

        #[tokio::test]
        async fn it_returns_its_version_and_counts() {
            let volume = volume();
            let publication = seed(&volume, vec![set("/app/A", "1"), set("/app/B", "2")]).await;

            let status = vaultemort_adapter::status(&volume.replica, &volume.root_token)
                .await
                .unwrap()
                .unwrap();

            assert_eq!(status.vault_id, publication.vault_id);
            assert_eq!(status.version.version, publication.version);
            assert_eq!(status.secret_count, 2);
            assert_eq!(status.admin_count, 1);
            assert!(status.is_admin);
        }

        #[tokio::test]
        async fn it_reports_a_member_token_as_not_admin() {
            let volume = volume();
            seed(&volume, vec![set("/app/A", "1")]).await;
            let member = member(&volume).await;

            let status = vaultemort_adapter::status(&volume.replica, &member.token)
                .await
                .unwrap()
                .unwrap();

            assert!(!status.is_admin);
        }
    }

    mod when_the_token_is_malformed {
        use super::*;

        #[tokio::test]
        async fn it_reports_a_library_failure() {
            let volume = volume();

            assert!(matches!(
                vaultemort_adapter::status(&volume.replica, "not-a-token").await,
                Err(ApiError::Internal(_))
            ));
        }
    }
}

mod publish {
    use super::*;

    mod when_the_expected_version_matches {
        use super::*;

        #[tokio::test]
        async fn it_commits_the_operations_and_returns_the_new_version() {
            let mut volume = volume();
            let peer = online_vault(&mut volume).await;
            let before = vaultemort_adapter::status(&volume.replica, &volume.root_token)
                .await
                .unwrap()
                .unwrap();
            let publication = vaultemort_adapter::publish(
                &volume.replica,
                volume.network.clone(),
                volume.root_token.clone(),
                vec![set("/app/A", "1")],
                before.version,
            )
            .await;
            stop_agent(peer).await;
            let publication = publication.unwrap();

            let vault = vault::read(&volume.replica, &volume.root_token)
                .await
                .unwrap();
            assert_eq!(vault.version.version, publication.version);
            assert_eq!(vault.secrets["/app/A"], "1");
        }
    }

    mod when_the_peer_disappears_after_sync {
        use super::*;

        #[tokio::test]
        async fn it_reports_the_unconfirmed_revision_without_promising_persistence() {
            let mut volume = volume();
            let peer = online_vault(&mut volume).await;
            let before = vaultemort_adapter::status(&volume.replica, &volume.root_token)
                .await
                .unwrap()
                .unwrap();
            stop_agent(peer).await;

            let result = vaultemort_adapter::publish(
                &volume.replica,
                offline_network(),
                volume.root_token.clone(),
                vec![set("/app/A", "1")],
                before.version,
            )
            .await;

            let Err(ApiError::Internal(error)) = result else {
                panic!("expected confirmation failure");
            };
            assert_eq!(
                error.message,
                "No peer confirmed the revision. Reload to check before retrying."
            );
            assert!(error.detail.starts_with("failed to confirm publication:"));
        }
    }

    mod when_the_vault_moved_on_since_the_expected_version {
        use super::*;

        #[tokio::test]
        async fn it_rejects_as_stale() {
            let volume = volume();
            seed(&volume, vec![set("/app/A", "1")]).await;

            let result = vaultemort_adapter::publish(
                &volume.replica,
                volume.network.clone(),
                volume.root_token.clone(),
                vec![set("/app/A", "2")],
                VaultVersion {
                    admins_version: 0,
                    version: 0,
                },
            )
            .await;

            assert!(matches!(result, Err(ApiError::StaleVault)));
        }
    }

    mod when_the_signer_is_a_member {
        use super::*;

        #[tokio::test]
        async fn it_reports_a_library_failure() {
            let volume = volume();
            let publication = seed(&volume, vec![set("/app/A", "1")]).await;
            let member = member(&volume).await;

            let result = vaultemort_adapter::publish(
                &volume.replica,
                volume.network.clone(),
                member.token,
                vec![set("/app/A", "2")],
                publication.vault_version(),
            )
            .await;

            assert!(matches!(result, Err(ApiError::Internal(_))));
        }
    }
}

mod generate_member {
    use super::*;

    #[tokio::test]
    async fn it_issues_a_member_of_the_same_vault() {
        let volume = volume();

        let generated = vaultemort_adapter::generate_member(volume.root_token.clone(), &[])
            .await
            .unwrap();

        let root = identity::parse_token(Some(&volume.root_token)).unwrap();
        assert_ne!(generated.id, identity::id(&root).to_string());
        assert!(identity::parse_token(Some(&generated.token)).is_ok());
    }

    #[tokio::test]
    async fn it_rejects_a_malformed_token() {
        let result = vaultemort_adapter::generate_member("bad".to_owned(), &[]).await;

        assert!(matches!(result, Err(ApiError::Internal(_))));
    }
}

mod sync {
    use super::*;

    mod when_a_peer_serves_the_vault {
        use super::*;

        #[tokio::test]
        async fn it_copies_the_vault_into_memory() {
            let volume = volume();
            let peer = seeded_peer(&volume).await;
            let replica = Storage::memory();
            let mut network = offline_network();
            network.peers = vec![peer.address.clone()];
            network.check_timeout = Duration::from_secs(10);

            let result =
                vaultemort_adapter::sync(&replica, network, volume.root_token.clone()).await;

            stop_agent(peer).await;
            assert_eq!(result, Ok(()));
            let vault = vault::read(&replica, &volume.root_token).await.unwrap();
            assert_eq!(vault.secrets["/app/SEED"], "seed");
        }
    }

    mod when_no_peer_is_reachable {
        use super::*;

        #[tokio::test]
        async fn it_fails_with_a_readable_error() {
            let volume = volume();

            let result = vaultemort_adapter::sync(
                &volume.replica,
                volume.network.clone(),
                volume.root_token.clone(),
            )
            .await;

            let Err(ApiError::Internal(error)) = result else {
                panic!("expected sync failure");
            };
            assert!(error.detail.starts_with("failed to sync vault:"));
            assert_eq!(
                error.message,
                "No vault peer confirmed the sync. Make sure a vault node is online."
            );
        }
    }

    mod when_the_replica_belongs_to_another_vault {
        use super::*;

        #[tokio::test]
        async fn it_fails() {
            let volume = volume();
            seed(&volume, vec![set("/app/A", "1")]).await;
            let stranger = crate::utils::test_support::volume();

            let result = vaultemort_adapter::sync(
                &volume.replica,
                volume.network.clone(),
                stranger.root_token,
            )
            .await;

            assert!(result.is_err());
        }
    }
}

mod member_id {
    use super::*;

    mod when_the_token_is_valid {
        use super::*;

        #[tokio::test]
        async fn it_returns_the_member_not_the_root() {
            let volume = volume();
            let member = member(&volume).await;

            let id = vaultemort_adapter::member_id(&member.token).unwrap();

            assert_eq!(id, member.id);
        }
    }
}

mod start_agent {
    use super::*;

    mod when_another_agent_owns_the_replica {
        use super::*;

        #[tokio::test]
        async fn it_requests_a_retry() {
            let volume = volume();
            let node = member(&volume).await;
            let peer = seeded_peer(&volume).await;
            let shutdown = CancellationToken::new();

            let result = tokio::time::timeout(
                Duration::from_secs(5),
                vaultemort_adapter::start_agent(
                    &node.token,
                    &peer.replica,
                    &volume.network,
                    &shutdown,
                    |_| {},
                ),
            )
            .await;

            stop_agent(peer).await;
            assert!(matches!(
                result,
                Ok(Ok(vaultemort_adapter::AgentExit::Retry))
            ));
        }
    }

    mod when_the_token_is_invalid {
        use super::*;

        #[tokio::test]
        async fn it_fails_without_retrying() {
            let replica = Storage::memory();
            let shutdown = CancellationToken::new();

            let result = vaultemort_adapter::start_agent(
                "bad",
                &replica,
                &offline_network(),
                &shutdown,
                |_| {},
            )
            .await;

            assert!(matches!(result, Err(ApiError::Internal(_))));
        }
    }
}
