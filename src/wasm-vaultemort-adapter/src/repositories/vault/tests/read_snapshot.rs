use super::*;

mod when_reading_as_admin {
    use super::*;

    #[tokio::test]
    async fn it_includes_secrets_members_and_labels() {
        let vault = test_vault();
        let regular = member(&vault).await;
        seed(
            &vault,
            vec![
                Operation::Set("/app/DB_URL".to_owned(), "postgres://local".to_owned()),
                Operation::AddMember("/app/".to_owned(), regular.id.clone()),
                Operation::SetLabel(regular.id.clone(), "worker".to_owned()),
            ],
        )
        .await;
        let parsed = validation::parse_token(&vault.root_token).unwrap();

        let snapshot = read_snapshot(&vault.replica, &parsed, &vault.root_token)
            .await
            .unwrap();

        assert!(snapshot.is_admin);
        assert_eq!(snapshot.session_member_id, vault.root_id);
        assert_eq!(snapshot.root_id, vault.root_id);
        assert_eq!(
            snapshot.secrets.get("/app/DB_URL").map(String::as_str),
            Some("postgres://local")
        );
        assert_eq!(
            snapshot.members.get("/app/"),
            Some(&vec![regular.id.clone()])
        );
        assert_eq!(
            snapshot.labels.get(&regular.id).map(String::as_str),
            Some("worker")
        );
    }
}

mod when_reading_as_regular_member {
    use super::*;

    #[tokio::test]
    async fn it_returns_empty_labels_and_visible_secrets() {
        let vault = test_vault();
        let regular = member(&vault).await;
        seed(
            &vault,
            vec![
                Operation::Set("/app/DB_URL".to_owned(), "postgres://local".to_owned()),
                Operation::AddMember("/app/".to_owned(), regular.id.clone()),
                Operation::SetLabel(regular.id.clone(), "worker".to_owned()),
            ],
        )
        .await;
        let parsed = validation::parse_token(&regular.token).unwrap();

        let snapshot = read_snapshot(&vault.replica, &parsed, &regular.token)
            .await
            .unwrap();

        assert!(!snapshot.is_admin);
        assert_eq!(snapshot.session_member_id, regular.id);
        assert!(snapshot.labels.is_empty());
        assert_eq!(
            snapshot.secrets.get("/app/DB_URL").map(String::as_str),
            Some("postgres://local")
        );
    }
}
