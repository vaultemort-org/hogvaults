use super::*;

mod when_the_name_is_new {
    use super::*;

    #[test]
    fn it_adds_the_connection() {
        let entry = mock_entry();

        save(&entry, connection("production")).unwrap();

        assert_eq!(list(&entry).unwrap(), vec![connection("production")]);
    }
}

mod when_saves_run_at_the_same_time {
    use super::*;
    use std::thread;

    #[test]
    fn it_keeps_every_connection() {
        let entry = mock_entry();

        thread::scope(|scope| {
            for index in 0..8 {
                let entry = &entry;
                scope.spawn(move || save(entry, connection(&format!("node-{index}"))).unwrap());
            }
        });

        assert_eq!(list(&entry).unwrap().len(), 8);
    }
}

mod when_the_name_is_already_saved {
    use super::*;

    #[test]
    fn it_replaces_the_previous_connection() {
        let entry = mock_entry();
        save(&entry, connection("production")).unwrap();
        let updated = SavedConnection {
            token: "rotated-token".to_owned(),
            peers: Vec::new(),
            ..connection("production")
        };

        save(&entry, updated.clone()).unwrap();

        assert_eq!(list(&entry).unwrap(), vec![updated]);
    }
}
