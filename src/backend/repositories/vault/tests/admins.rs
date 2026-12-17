use super::*;

mod when_a_vault_is_synced {
    use super::*;

    #[tokio::test]
    async fn it_returns_the_enrolled_admin_ids() {
        let mut volume = volume();
        create_vault(&volume).await;
        let admin = delegated_admin(&volume).await;
        let peer = serve(&mut volume).await;
        let replica = sync_to_memory(volume.network.clone(), &volume.root_token)
            .await
            .unwrap();
        stop_agent(peer).await;
        let root_id = validation::token_member_id(&volume.root_token).unwrap();

        let admin_ids = admins(&replica, &volume.root_token).await.unwrap();

        assert!(admin_ids.contains(&root_id));
        assert!(admin_ids.contains(&admin.id));
    }
}

mod when_the_vault_is_missing {
    use super::*;

    #[tokio::test]
    async fn it_returns_an_empty_list() {
        let volume = volume();
        let replica = Storage::file(volume.path.join("missing.json"));

        let admin_ids = admins(&replica, &volume.root_token).await.unwrap();

        assert!(admin_ids.is_empty());
    }
}
