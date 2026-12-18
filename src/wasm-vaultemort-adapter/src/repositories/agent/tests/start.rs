use super::*;

mod when_a_peer_serves_the_vault {
    use super::*;

    #[tokio::test]
    async fn it_syncs_and_registers_the_active_node() {
        let _guard = TEST_LOCK.lock().await;
        stop().await;
        let vault_fixture = test_vault();
        seed(&vault_fixture, vec![]).await;
        let second_admin = delegated_admin(&vault_fixture).await;
        let (peer_addr, stop_peer) = start_local_peer(&vault_fixture).await;

        let storage = start(second_admin.token.clone(), vec![peer_addr])
            .await
            .unwrap();

        let active = read_active(&second_admin.token).await.unwrap();
        let snapshot = vault::read_snapshot(&storage, &second_admin.token)
            .await
            .unwrap();
        let active_snapshot = vault::read_snapshot(&active, &second_admin.token)
            .await
            .unwrap();
        stop().await;
        stop_peer.cancel();

        assert!(snapshot.admin_ids.contains(&second_admin.id));
        assert_eq!(active_snapshot.vault_id, snapshot.vault_id);
    }
}

mod when_startup_fails {
    use super::*;

    #[tokio::test]
    async fn it_stops_the_previous_node_and_returns_an_error() {
        let _guard = TEST_LOCK.lock().await;
        stop().await;
        let vault_fixture = test_vault();
        seed(&vault_fixture, vec![]).await;
        let second_admin = delegated_admin(&vault_fixture).await;
        let (peer_addr, stop_peer) = start_local_peer(&vault_fixture).await;
        start(second_admin.token.clone(), vec![peer_addr])
            .await
            .unwrap();

        let result = start("invalid".to_owned(), Vec::new()).await;

        let active = read_active(&second_admin.token).await;
        stop().await;
        stop_peer.cancel();

        assert!(matches!(result, Err(WasmError::Internal(_))));
        assert!(active.is_none());
    }
}
