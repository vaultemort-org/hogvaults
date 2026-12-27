use super::*;

mod when_the_connection_is_saved {
    use super::*;

    #[test]
    fn it_returns_its_token_and_peers() {
        let entry = mock_entry();
        save(&entry, connection("production")).unwrap();

        let saved = read(&entry, "production").unwrap();

        assert_eq!(saved, Some(connection("production")));
    }
}

mod when_the_connection_is_missing {
    use super::*;

    #[test]
    fn it_returns_none() {
        let entry = mock_entry();
        save(&entry, connection("production")).unwrap();

        let saved = read(&entry, "staging").unwrap();

        assert_eq!(saved, None);
    }
}
