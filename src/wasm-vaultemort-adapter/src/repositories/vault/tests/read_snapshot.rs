use super::*;

mod when_reading_as_admin {
    use super::*;

    #[tokio::test]
    async fn it_includes_secrets_members_and_metadata() {
        let vault = test_vault();
        let regular = member(&vault).await;
        let label_key = format!("member:{}:label", regular.id);
        seed(
            &vault,
            vec![
                Operation::Set("/app/DB_URL".to_owned(), "postgres://local".to_owned()),
                Operation::AddMember("/app/".to_owned(), regular.id.clone()),
                Operation::SetMetadata(label_key.clone(), "worker".to_owned()),
                Operation::SetMetadata(
                    "secret:/app/DB_URL:note".to_owned(),
                    "primary db".to_owned(),
                ),
            ],
        )
        .await;

        let snapshot = read_snapshot(&vault.replica, &vault.root_token)
            .await
            .unwrap();

        assert!(snapshot.is_admin);
        assert_eq!(
            snapshot.secrets.get("/app/DB_URL").map(String::as_str),
            Some("postgres://local")
        );
        assert_eq!(snapshot.members.get("/app/"), Some(&vec![regular.id.clone()]));
        assert_eq!(
            snapshot.metadata.get(&label_key).map(String::as_str),
            Some("worker")
        );
        assert_eq!(
            snapshot
                .metadata
                .get("secret:/app/DB_URL:note")
                .map(String::as_str),
            Some("primary db")
        );

        let signed: SignedVault = serde_json::from_str(&snapshot.encrypted_vault).unwrap();
        assert_eq!(signed.content.version, snapshot.version);
        assert!(signed.content.secrets.contains_key("/app/DB_URL"));
        assert!(!snapshot.encrypted_vault.contains("postgres://local"));
    }
}

mod when_reading_as_regular_member {
    use super::*;

    #[tokio::test]
    async fn it_returns_empty_metadata_and_visible_secrets() {
        let vault = test_vault();
        let regular = member(&vault).await;
        let label_key = format!("member:{}:label", regular.id);
        seed(
            &vault,
            vec![
                Operation::Set("/app/DB_URL".to_owned(), "postgres://local".to_owned()),
                Operation::AddMember("/app/".to_owned(), regular.id.clone()),
                Operation::SetMetadata(label_key, "worker".to_owned()),
            ],
        )
        .await;

        let snapshot = read_snapshot(&vault.replica, &regular.token).await.unwrap();

        assert!(!snapshot.is_admin);
        assert!(snapshot.metadata.is_empty());
        assert_eq!(
            snapshot.secrets.get("/app/DB_URL").map(String::as_str),
            Some("postgres://local")
        );

        let signed: SignedVault = serde_json::from_str(&snapshot.encrypted_vault).unwrap();
        assert_eq!(signed.content.version, snapshot.version);
        assert!(signed.content.secrets.contains_key("/app/DB_URL"));
        assert!(!snapshot.encrypted_vault.contains("postgres://local"));
    }
}
