use super::*;

mod when_no_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_returns_false() {
        let _guard = TEST_LOCK.lock().await;
        stop().await;

        let reconnected = reconnect().await.unwrap();

        assert!(!reconnected);
    }
}

mod when_a_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_restarts_the_node_and_returns_true() {
        let _guard = TEST_LOCK.lock().await;
        stop().await;
        let vault_fixture = test_vault();
        seed(&vault_fixture, vec![]).await;
        let second_admin = delegated_admin(&vault_fixture).await;
        let (peer_addr, stop_peer) = start_local_peer(&vault_fixture).await;
        start(second_admin.token.clone(), vec![peer_addr])
            .await
            .unwrap();

        let reconnected = reconnect().await.unwrap();

        let active = read_active(&second_admin.token).await;
        stop().await;
        stop_peer.cancel();

        assert!(reconnected);
        assert!(active.is_some());
    }

    #[tokio::test]
    async fn it_clears_the_slot_and_returns_an_error_when_restart_fails() {
        let _guard = TEST_LOCK.lock().await;
        stop().await;
        let (done_tx, done_rx) = watch::channel(true);
        drop(done_tx);
        *ACTIVE_NODE.lock().await = Some(RunningNode {
            config: NodeConfig {
                token: "invalid".to_owned(),
                peers: Vec::new(),
                storage: Storage::memory(),
            },
            shutdown: CancellationToken::new(),
            done: done_rx,
        });

        let result = reconnect().await;

        let active = read_active("invalid").await;
        stop().await;

        assert!(matches!(result, Err(WasmError::Internal(_))));
        assert!(active.is_none());
    }
}
