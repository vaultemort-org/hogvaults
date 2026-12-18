use super::*;

mod when_no_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_executes_the_action_and_returns_its_result() {
        let _guard = TEST_LOCK.lock().await;
        stop().await;

        let value = with_paused(|| async { Ok::<_, WasmError>((42, Storage::memory())) })
            .await
            .unwrap();

        assert_eq!(value, 42);
    }

    #[tokio::test]
    async fn it_propagates_action_errors() {
        let _guard = TEST_LOCK.lock().await;
        stop().await;

        let result = with_paused(|| async {
            Err::<((), Storage), WasmError>(WasmError::BadRequest("invalid".to_owned()))
        })
        .await;

        assert_eq!(result, Err(WasmError::BadRequest("invalid".to_owned())));
    }
}

mod when_a_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_stops_before_the_action_and_restarts_with_updated_storage() {
        let _guard = TEST_LOCK.lock().await;
        stop().await;
        let vault_fixture = test_vault();
        seed(&vault_fixture, vec![]).await;
        let second_admin = delegated_admin(&vault_fixture).await;
        let (peer_addr, stop_peer) = start_local_peer(&vault_fixture).await;
        let stopped = Arc::new(AtomicBool::new(false));
        install_fake_node(
            second_admin.token.clone(),
            vec![peer_addr],
            Storage::memory(),
            stopped.clone(),
        )
        .await;

        let stopped_for_action = stopped.clone();
        let value = with_paused(|| async move {
            assert!(stopped_for_action.load(Ordering::SeqCst));
            Ok::<_, WasmError>(("published", Storage::memory()))
        })
        .await
        .unwrap();

        let active = read_active(&second_admin.token).await.unwrap();
        let snapshot = vault::read_snapshot(&active, &second_admin.token)
            .await
            .unwrap();
        stop().await;
        stop_peer.cancel();

        assert_eq!(value, "published");
        assert!(snapshot.admin_ids.contains(&second_admin.id));
    }

    #[tokio::test]
    async fn it_restores_the_previous_storage_when_the_action_fails() {
        let _guard = TEST_LOCK.lock().await;
        stop().await;
        let vault_fixture = test_vault();
        seed(&vault_fixture, vec![]).await;
        let second_admin = delegated_admin(&vault_fixture).await;
        let (peer_addr, stop_peer) = start_local_peer(&vault_fixture).await;
        let stopped = Arc::new(AtomicBool::new(false));
        install_fake_node(
            second_admin.token.clone(),
            vec![peer_addr],
            Storage::memory(),
            stopped.clone(),
        )
        .await;

        let result = with_paused(|| async {
            Err::<((), Storage), WasmError>(WasmError::BadRequest("failed".to_owned()))
        })
        .await;

        let active = read_active(&second_admin.token).await.unwrap();
        let snapshot = vault::read_snapshot(&active, &second_admin.token)
            .await
            .unwrap();
        stop().await;
        stop_peer.cancel();

        assert!(stopped.load(Ordering::SeqCst));
        assert_eq!(result, Err(WasmError::BadRequest("failed".to_owned())));
        assert!(snapshot.admin_ids.contains(&second_admin.id));
    }
}

// support
async fn install_fake_node(
    token: String,
    peers: Vec<EndpointAddr>,
    storage: Storage,
    stopped: Arc<AtomicBool>,
) {
    let shutdown = CancellationToken::new();
    let (done_tx, done_rx) = watch::channel(false);
    let wait_shutdown = shutdown.clone();
    tokio::spawn(async move {
        wait_shutdown.cancelled().await;
        stopped.store(true, Ordering::SeqCst);
        done_tx.send_replace(true);
    });

    *ACTIVE_NODE.lock().await = Some(RunningNode {
        config: NodeConfig {
            token,
            peers,
            storage,
        },
        shutdown,
        done: done_rx,
    });
}
