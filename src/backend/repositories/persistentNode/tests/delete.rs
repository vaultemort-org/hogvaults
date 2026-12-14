use super::*;

mod when_the_node_exists {
    use super::*;

    #[tokio::test]
    async fn it_removes_the_node_folder() {
        let volume = volume();
        let node = member(&volume).await;
        write(&volume.path, &node.id, &node.token).unwrap();

        delete(&volume.path, &node.id).unwrap();

        assert!(!volume.path.join(&node.id).exists());
    }
}

mod when_the_node_does_not_exist {
    use super::*;

    #[test]
    fn it_succeeds() {
        let volume = volume();

        let result = delete(&volume.path, "missing");

        assert_eq!(result, Ok(()));
        assert!(!volume.path.join("missing").exists());
    }
}
