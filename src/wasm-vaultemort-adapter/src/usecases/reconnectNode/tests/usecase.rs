use super::*;

mod when_no_session_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_returns_false() {
        let _guard = agent::test_lock().await;
        agent::stop().await;

        let reconnected = reconnect_node_usecase().await.unwrap();

        assert!(!reconnected);
    }
}

mod when_a_session_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_reconnects_and_returns_true() {
        let _guard = agent::test_lock().await;
        agent::stop().await;
        let vault_fixture = test_vault();
        seed(&vault_fixture, vec![]).await;
        let second_admin = delegated_admin(&vault_fixture).await;
        let (peer_addr, stop_peer) = start_local_peer(&vault_fixture).await;
        agent::start(second_admin.token.clone(), vec![peer_addr])
            .await
            .unwrap();

        let reconnected = reconnect_node_usecase().await.unwrap();

        agent::stop().await;
        stop_peer.cancel();

        assert!(reconnected);
    }
}
