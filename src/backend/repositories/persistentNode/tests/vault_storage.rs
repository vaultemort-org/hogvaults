use super::*;

mod when_a_node_id_is_given {
    use super::*;

    #[test]
    fn it_lives_in_the_node_folder() {
        let volume = volume();

        let storage = vault_storage(&volume.path, "node-id");

        let Storage::File(path) = storage else {
            panic!("expected file storage");
        };
        assert_eq!(path, volume.path.join("node-id").join("vaultemort.json"));
    }
}
