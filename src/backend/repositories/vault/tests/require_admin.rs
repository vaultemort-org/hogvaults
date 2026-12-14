use super::*;

mod when_checking_admin_access {
    use super::*;

    #[tokio::test]
    async fn it_accepts_root_and_delegated_admins_and_rejects_workers() {
        let mut volume = volume();
        create_vault(&volume).await;
        let admin = delegated_admin(&volume).await;
        let worker = member(&volume).await;
        let peer = serve(&mut volume).await;

        let replica = sync_to_memory(volume.network.clone(), &worker.token)
            .await
            .unwrap();
        let root_id = vaultemort_adapter::member_id(&volume.root_token).unwrap();

        require_admin(&replica, &worker.token, &root_id)
            .await
            .unwrap();
        require_admin(&replica, &worker.token, &admin.id)
            .await
            .unwrap();

        let rejected = rejection(require_admin(&replica, &worker.token, &worker.id).await);
        assert!(matches!(rejected, ApiError::Unauthorized(_)));

        stop_agent(peer).await;
    }
}
