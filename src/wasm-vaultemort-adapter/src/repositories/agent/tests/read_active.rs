use super::*;

mod when_no_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_returns_none() {
        let _guard = TEST_LOCK.lock().await;
        stop().await;

        let active = read_active("any-token").await;

        assert!(active.is_none());
    }
}

mod when_a_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_returns_storage_only_for_the_matching_token() {
        let _guard = TEST_LOCK.lock().await;
        stop().await;
        let (done_tx, done_rx) = watch::channel(false);
        *ACTIVE_NODE.lock().await = Some(RunningNode {
            config: NodeConfig {
                token: "active-token".to_owned(),
                peers: Vec::new(),
                storage: Storage::memory(),
            },
            shutdown: CancellationToken::new(),
            done: done_rx,
        });

        let matching = read_active("active-token").await;
        let mismatched = read_active("other-token").await;
        done_tx.send_replace(true);
        stop().await;

        assert!(matching.is_some());
        assert!(mismatched.is_none());
    }
}
