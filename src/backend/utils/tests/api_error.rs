use axum::{body::to_bytes, http::StatusCode, response::IntoResponse};
use serde_json::{Value, json};
use vaultemort::{PublishError, UsecaseError, usecases::list_secrets::ParamError};

use crate::utils::api_error::ApiError;

async fn respond(error: ApiError) -> (StatusCode, Value) {
    let response = error.into_response();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();

    (status, serde_json::from_slice(&bytes).unwrap())
}

mod into_response {
    use super::*;

    mod for_a_bad_request {
        use super::*;

        #[tokio::test]
        async fn it_responds_400_with_the_message() {
            let (status, body) = respond(ApiError::BadRequest("Nope.".to_owned())).await;

            assert_eq!(status, StatusCode::BAD_REQUEST);
            assert_eq!(body, json!({ "code": "bad_request", "error": "Nope." }));
        }
    }

    mod for_an_unauthorized_request {
        use super::*;

        #[tokio::test]
        async fn it_responds_401_with_the_message() {
            let (status, body) = respond(ApiError::Unauthorized("Who?".to_owned())).await;

            assert_eq!(status, StatusCode::UNAUTHORIZED);
            assert_eq!(body, json!({ "code": "unauthorized", "error": "Who?" }));
        }
    }

    mod for_a_stale_vault {
        use super::*;

        #[tokio::test]
        async fn it_responds_409_asking_to_reload() {
            let (status, body) = respond(ApiError::StaleVault).await;

            assert_eq!(status, StatusCode::CONFLICT);
            assert_eq!(body["code"], "stale_vault");
            assert!(
                body["error"]
                    .as_str()
                    .unwrap()
                    .contains("Reload the latest version")
            );
        }
    }

    mod for_a_rate_limited_request {
        use super::*;

        #[tokio::test]
        async fn it_responds_429() {
            let (status, body) = respond(ApiError::RateLimited).await;

            assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
            assert_eq!(body["code"], "rate_limited");
        }
    }

    mod for_a_provider_error {
        use super::*;

        #[tokio::test]
        async fn it_responds_502_with_the_message() {
            let (status, body) = respond(ApiError::Provider("Upstream failed.".to_owned())).await;

            assert_eq!(status, StatusCode::BAD_GATEWAY);
            assert_eq!(
                body,
                json!({ "code": "provider_error", "error": "Upstream failed." })
            );
        }
    }

    mod for_an_internal_error {
        use super::*;

        #[tokio::test]
        async fn it_hides_the_source_error() {
            let (status, body) = respond(ApiError::internal(
                "failed to write vault: disk full".to_owned(),
            ))
            .await;

            assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
            assert_eq!(
                body,
                json!({ "code": "internal_error", "error": "Operation failed on the server." })
            );
        }
    }
}

mod from_usecase_error {
    use super::*;

    mod when_the_library_rejects_validated_params {
        use super::*;

        #[test]
        fn it_keeps_the_library_error_internal() {
            for reason in [
                ParamError::InvalidToken,
                ParamError::WrongVault,
                ParamError::Unauthorized,
                ParamError::InvalidPath,
            ] {
                let expected = format!("failed to execute Vaultemort request: {reason}");

                let error = ApiError::from(UsecaseError::InvalidParams(reason));

                assert_eq!(error, ApiError::internal(expected));
            }
        }
    }

    mod when_the_draft_is_stale {
        use super::*;

        #[test]
        fn it_maps_to_stale_vault() {
            let error = UsecaseError::Failure(anyhow::Error::new(PublishError::StaleDraft));

            assert_eq!(ApiError::from(error), ApiError::StaleVault);
        }
    }

    mod when_anything_else_fails {
        use super::*;

        #[test]
        fn it_maps_to_a_generic_internal_error() {
            let error = UsecaseError::Failure(anyhow::anyhow!("disk exploded"));

            assert_eq!(
                ApiError::from(error),
                ApiError::internal(
                    "failed to execute Vaultemort request: disk exploded".to_owned()
                )
            );
        }
    }
}
