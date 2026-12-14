use super::*;

mod when_nodes_belong_to_different_vaults {
    use super::*;

    #[tokio::test]
    async fn it_returns_only_nodes_of_the_token_vault() {
        let own_volume = volume();
        let own = member(&own_volume).await;
        let stranger_volume = volume();
        let stranger = member(&stranger_volume).await;
        write(&own_volume.path, &own.id, &own.token).unwrap();
        write(&own_volume.path, &stranger.id, &stranger.token).unwrap();

        let ids = ids_in_vault(&own_volume.path, &own_volume.root_token).unwrap();

        assert_eq!(ids, vec![own.id]);
    }
}

mod when_the_volume_is_missing {
    use super::*;

    #[test]
    fn it_returns_no_ids() {
        let volume = volume();

        let ids = ids_in_vault(&volume.path.join("missing"), &volume.root_token).unwrap();

        assert!(ids.is_empty());
    }
}
