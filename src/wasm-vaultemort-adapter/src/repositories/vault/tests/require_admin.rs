use super::*;

mod when_token_is_delegated_admin {
    use super::*;

    #[tokio::test]
    async fn it_succeeds() {
        let vault = test_vault();
        seed(&vault, vec![Operation::Set("/app/KEY".to_owned(), "val".to_owned())]).await;
        let admin = delegated_admin(&vault).await;

        let result = require_admin(&vault.replica, &admin.token).await;

        assert!(result.is_ok());
    }
}

mod when_token_is_not_admin {
    use super::*;

    #[tokio::test]
    async fn it_returns_unauthorized() {
        let vault = test_vault();
        let regular = member(&vault).await;
        seed(
            &vault,
            vec![
                Operation::Set("/app/KEY".to_owned(), "val".to_owned()),
                Operation::AddMember("/app/".to_owned(), regular.id.clone()),
            ],
        )
        .await;

        let error = rejection(require_admin(&vault.replica, &regular.token).await);

        assert_eq!(
            error,
            WasmError::Unauthorized("Admin token is required.".to_owned())
        );
    }
}

mod when_vault_is_missing {
    use super::*;

    #[tokio::test]
    async fn it_returns_unauthorized() {
        let vault = test_vault();

        let error = rejection(require_admin(&vault.replica, &vault.root_token).await);

        assert_eq!(
            error,
            WasmError::Unauthorized("Vault not found for this token.".to_owned())
        );
    }
}
