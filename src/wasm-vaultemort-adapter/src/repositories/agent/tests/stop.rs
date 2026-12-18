use super::*;

mod when_no_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_completes_without_error() {
        let _guard = TEST_LOCK.lock().await;

        stop().await;

        assert!(ACTIVE_NODE.lock().await.is_none());
    }
}
