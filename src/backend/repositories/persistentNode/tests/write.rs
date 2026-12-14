use super::*;

mod when_a_node_is_saved {
    use super::*;

    #[tokio::test]
    async fn it_stores_the_token_readable_only_by_the_owner() {
        let volume = volume();
        let node = member(&volume).await;

        write(&volume.path, &node.id, &node.token).unwrap();

        let token_path = volume.path.join(&node.id).join("token");
        assert_eq!(fs::read_to_string(&token_path).unwrap(), node.token);
        let mode = fs::metadata(&token_path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
