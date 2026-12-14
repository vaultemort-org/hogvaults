use super::*;

mod when_the_volume_does_not_exist {
    use super::*;

    #[test]
    fn it_returns_no_nodes() {
        let volume = volume();

        let nodes = list(&volume.path.join("missing")).unwrap();

        assert!(nodes.is_empty());
    }
}

mod when_nodes_are_stored {
    use super::*;

    #[test]
    fn it_lists_nodes_in_id_order_and_skips_unrelated_folders() {
        let volume = volume();
        write(&volume.path, "b", "second").unwrap();
        write(&volume.path, "a", "first").unwrap();
        fs::create_dir(volume.path.join("unrelated")).unwrap();

        let nodes = list(&volume.path).unwrap();

        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].id, "a");
        assert_eq!(nodes[0].token, "first");
        assert_eq!(nodes[1].id, "b");
        assert_eq!(nodes[1].token, "second");
    }
}

mod when_the_token_file_ends_with_a_newline {
    use super::*;

    #[test]
    fn it_returns_the_token_without_the_newline() {
        let volume = volume();
        write(&volume.path, "node", "token\n").unwrap();

        let nodes = list(&volume.path).unwrap();

        assert_eq!(nodes[0].token, "token");
    }
}
