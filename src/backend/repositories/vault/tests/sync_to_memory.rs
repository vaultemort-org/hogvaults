use super::*;

mod when_a_peer_serves_the_vault {
    use super::*;

    #[tokio::test]
    async fn it_returns_a_memory_replica_that_remains_readable_offline() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;

        let result = sync_to_memory(volume.network.clone(), &volume.root_token).await;

        stop_agent(peer).await;
        let replica = result.unwrap();
        assert!(matches!(replica, Storage::Memory(_)));
        let admins = vaultemort_adapter::admins(&replica, &volume.root_token)
            .await
            .unwrap();
        assert_eq!(admins.len(), 1);
    }
}

mod when_an_admin_is_revoked_between_requests {
    use super::*;

    #[tokio::test]
    async fn it_isolates_the_two_replicas_and_checks_the_current_grant() {
        let mut volume = volume();
        create_vault(&volume).await;
        let admin = delegated_admin(&volume).await;
        let peer = serve(&mut volume).await;
        let first = sync_to_memory(volume.network.clone(), &admin.token)
            .await
            .unwrap();
        stop_agent(peer).await;
        volume.network = offline_network();
        revoke_admin(&volume, &admin).await;
        let peer = serve(&mut volume).await;

        let second = sync_to_memory(volume.network.clone(), &admin.token)
            .await
            .unwrap();

        stop_agent(peer).await;
        let original = vaultemort_adapter::admins(&first, &admin.token)
            .await
            .unwrap();
        let current = vaultemort_adapter::admins(&second, &admin.token)
            .await
            .unwrap();
        assert!(original.contains(&admin.id));
        assert!(!current.contains(&admin.id));
    }
}

mod when_no_peer_is_reachable {
    use super::*;

    #[tokio::test]
    async fn it_fails() {
        let volume = volume();

        let result = sync_to_memory(volume.network.clone(), &volume.root_token).await;

        assert!(matches!(result, Err(ApiError::Internal(_))));
    }
}
