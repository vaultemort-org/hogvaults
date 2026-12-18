use super::*;

mod when_a_peer_serves_the_vault {
    use super::*;

    #[tokio::test]
    async fn it_starts_the_session_node_and_returns_the_snapshot() {
        let _guard = agent::test_lock().await;
        agent::stop().await;
        let vault_fixture = test_vault();
        seed(&vault_fixture, vec![]).await;
        let second_admin = delegated_admin(&vault_fixture).await;
        let (peer_addr, stop_peer) = start_local_peer(&vault_fixture).await;
        let peer_ids_json = serde_json::to_string(&vec![peer_addr.id.to_string()]).unwrap();

        let snapshot = start_node_usecase(RawParams {
            token: second_admin.token.clone(),
            peer_ids_json,
        })
        .await
        .unwrap();

        let active = agent::read_active(&second_admin.token).await;
        agent::stop().await;
        stop_peer.cancel();

        assert_eq!(snapshot.session_member_id, second_admin.id);
        assert_eq!(snapshot.root_id, vault_fixture.root_id);
        assert!(snapshot.is_admin);
        assert!(active.is_some());
    }
}
