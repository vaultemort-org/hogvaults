use super::*;

mod when_no_session_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_returns_an_internal_error() {
        let _guard = agent::test_lock().await;
        let vault = test_vault();
        agent::stop().await;

        let result = read_active_vault_usecase(RawParams {
            token: vault.root_token,
        })
        .await;

        assert!(matches!(result, Err(WasmError::Internal(_))));
    }
}

mod when_a_session_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_returns_the_vault_snapshot() {
        let _guard = agent::test_lock().await;
        agent::stop().await;
        let vault_fixture = test_vault();
        seed(&vault_fixture, vec![]).await;
        let second_admin = delegated_admin(&vault_fixture).await;
        let (peer_addr, stop_peer) = start_local_peer(&vault_fixture).await;
        agent::start(second_admin.token.clone(), vec![peer_addr])
            .await
            .unwrap();

        let snapshot = read_active_vault_usecase(RawParams {
            token: second_admin.token.clone(),
        })
        .await
        .unwrap();

        agent::stop().await;
        stop_peer.cancel();

        assert_eq!(snapshot.session_member_id, second_admin.id);
        assert_eq!(snapshot.root_id, vault_fixture.root_id);
        assert!(snapshot.is_admin);
    }
}
