use super::*;

mod when_no_session_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_succeeds() {
        let _guard = agent::test_lock().await;

        let result = stop_node_usecase().await;

        assert!(result.is_ok());
    }
}

mod when_a_session_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_stops_the_active_node() {
        let _guard = agent::test_lock().await;
        agent::stop().await;
        let vault_fixture = test_vault();
        seed(&vault_fixture, vec![]).await;
        let second_admin = delegated_admin(&vault_fixture).await;
        let (peer_addr, stop_peer) = start_local_peer(&vault_fixture).await;
        agent::start(second_admin.token.clone(), vec![peer_addr])
            .await
            .unwrap();

        stop_node_usecase().await.unwrap();

        let active = agent::read_active(&second_admin.token).await;
        stop_peer.cancel();

        assert!(active.is_none());
    }
}
