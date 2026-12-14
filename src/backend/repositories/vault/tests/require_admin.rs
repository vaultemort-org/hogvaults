use super::*;

mod when_the_replica_has_no_vault {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_unauthorized() {
        let volume = volume();

        let result = require_admin(&volume.replica, &volume.root_token).await;

        assert_eq!(
            result,
            Err(ApiError::Unauthorized(
                "Admin token is required.".to_owned()
            ))
        );
    }
}

mod when_the_token_belongs_to_an_admin {
    use super::*;

    #[tokio::test]
    async fn it_lets_it_through() {
        let volume = volume();
        create_vault(&volume).await;

        let result = require_admin(&volume.replica, &volume.root_token).await;

        assert_eq!(result, Ok(()));
    }
}

mod when_the_token_belongs_to_a_member {
    use super::*;

    #[tokio::test]
    async fn it_rejects_as_unauthorized() {
        let volume = volume();
        create_vault(&volume).await;
        let member = member(&volume).await;

        let result = require_admin(&volume.replica, &member.token).await;

        assert_eq!(
            result,
            Err(ApiError::Unauthorized(
                "Admin token is required.".to_owned()
            ))
        );
    }
}
