use super::*;

mod when_nothing_is_saved {
    use super::*;

    #[test]
    fn it_returns_no_connections() {
        let entry = mock_entry();

        let connections = list(&entry).unwrap();

        assert!(connections.is_empty());
    }
}

mod when_connections_are_saved {
    use super::*;

    #[test]
    fn it_returns_them_in_name_order() {
        let entry = mock_entry();
        save(&entry, connection("staging")).unwrap();
        save(&entry, connection("production")).unwrap();

        let connections = list(&entry).unwrap();

        assert_eq!(
            connections,
            vec![connection("production"), connection("staging")]
        );
    }
}

mod when_the_keyring_fails {
    use super::*;

    #[test]
    fn it_returns_the_error() {
        let entry = mock_entry();
        let mock: &MockCredential = entry.get_credential().downcast_ref().unwrap();
        mock.set_error(KeyringError::PlatformFailure("locked".into()));

        let result = list(&entry);

        assert!(
            result
                .unwrap_err()
                .starts_with("Could not read saved connections")
        );
    }
}
