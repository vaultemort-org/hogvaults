use super::*;

mod when_the_replica_has_no_vault {
    use super::*;

    #[tokio::test]
    async fn it_reports_the_missing_vault() {
        let volume = volume();

        let result = read(&volume.replica, &volume.root_token).await;

        assert!(matches!(result, Err(ApiError::Internal(_))));
    }
}

mod when_the_replica_has_a_vault {
    use super::*;

    #[tokio::test]
    async fn it_returns_decrypted_secrets_and_members_grouped_by_path() {
        let volume = volume();
        let first = member(&volume).await;
        let second = member(&volume).await;
        let publication = seed(
            &volume,
            vec![
                set("/app/DB_URL", "postgres://db"),
                set("/prod/KEY", "k"),
                Operation::SetLabel(first.id.clone(), "Worker".to_owned()),
                Operation::AddMember("/app/".to_owned(), first.id.clone()),
                Operation::AddMember("/app/".to_owned(), second.id.clone()),
            ],
        )
        .await;

        let vault = read(&volume.replica, &volume.root_token).await.unwrap();

        assert_eq!(vault.vault_id, publication.vault_id);
        assert_eq!(vault.version.version, publication.version);
        assert_eq!(vault.secrets["/app/DB_URL"], "postgres://db");
        assert_eq!(vault.secrets["/prod/KEY"], "k");
        assert_eq!(vault.labels[&first.id], "Worker");

        let mut app_members = vault.members["/app/"].clone();
        app_members.sort();
        let mut expected = vec![first.id, second.id];
        expected.sort();
        assert_eq!(app_members, expected);
    }
}

mod when_the_token_is_malformed {
    use super::*;

    #[tokio::test]
    async fn it_reports_an_invalid_library_call() {
        let volume = volume();
        seed(&volume, vec![set("/app/A", "1")]).await;

        let result = read(&volume.replica, "not-a-token").await;

        assert!(matches!(result, Err(ApiError::Internal(_))));
    }
}

// support
fn set(path: &str, value: &str) -> Operation {
    Operation::Set(path.to_owned(), value.to_owned())
}
