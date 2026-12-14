use super::*;

mod when_listing_ids_in_vault {
    use super::*;

    #[tokio::test]
    async fn it_filters_nodes_by_vault_topic() {
        let volume = volume();
        let node = member(&volume).await;
        write(&volume.path, &node.id, &node.token).unwrap();

        let other_volume = super::volume();
        let other_node = member(&other_volume).await;
        write(&volume.path, &other_node.id, &other_node.token).unwrap();

        let root = validation::token_root(&volume.root_token);
        let topic = validation::token_topic(&volume.root_token);
        let ids = ids_in_vault(&volume.path, root, topic).unwrap();

        assert_eq!(ids, vec![node.id]);
    }
}
