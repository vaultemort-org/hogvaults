use super::*;

mod when_the_connection_is_saved {
    use super::*;

    #[test]
    fn it_removes_only_that_connection() {
        let entry = mock_entry();
        save(&entry, connection("production")).unwrap();
        save(&entry, connection("staging")).unwrap();

        forget(&entry, "production").unwrap();

        assert_eq!(list(&entry).unwrap(), vec![connection("staging")]);
    }
}

mod when_the_connection_is_missing {
    use super::*;

    #[test]
    fn it_keeps_the_other_connections() {
        let entry = mock_entry();
        save(&entry, connection("production")).unwrap();

        forget(&entry, "staging").unwrap();

        assert_eq!(list(&entry).unwrap(), vec![connection("production")]);
    }
}
