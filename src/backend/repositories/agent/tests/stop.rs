use super::*;

mod when_the_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_removes_it() {
        let volume = volume();
        let node = member(&volume).await;
        start(
            &volume.agents,
            &node.id,
            node.token.clone(),
            Storage::memory(),
            volume.network.clone(),
        )
        .await;

        stop(&volume.agents, &node.id).await;

        assert!(volume.agents.lock().await.is_empty());
    }
}

mod when_no_node_is_running {
    use super::*;

    #[tokio::test]
    async fn it_does_nothing() {
        let volume = volume();

        stop(&volume.agents, "missing").await;

        assert!(volume.agents.lock().await.is_empty());
    }
}

mod when_another_agent_owns_the_replica {
    use super::*;

    #[tokio::test]
    async fn it_cancels_the_retry_without_waiting_for_backoff() {
        let volume = volume();
        let peer = seeded_peer(&volume).await;
        let node = member(&volume).await;
        start(
            &volume.agents,
            &node.id,
            node.token,
            peer.replica.clone(),
            volume.network,
        )
        .await;
        // Give the first attempt time to hit the replica lease before stopping it.
        time::sleep(Duration::from_millis(100)).await;

        let result =
            time::timeout(Duration::from_millis(500), stop(&volume.agents, &node.id)).await;

        stop_agent(peer).await;
        assert!(result.is_ok());
        assert!(volume.agents.lock().await.is_empty());
    }
}
