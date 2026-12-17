use serde_json::Value;
use vaultemort::{PublishError, UsecaseError, usecases::list_secrets::ParamError};

use crate::utils::wasm_error::{WasmError, encode_error};

mod from_usecase_error {
    use super::*;

    mod when_invalid_params {
        use super::*;

        #[test]
        fn it_maps_to_bad_request() {
            let reason = ParamError::InvalidPath;
            let expected = reason.to_string();

            let mapped = WasmError::from(UsecaseError::InvalidParams(reason));

            assert_eq!(mapped, WasmError::BadRequest(expected));
        }
    }

    mod when_stale_draft {
        use super::*;

        #[test]
        fn it_maps_to_stale_vault() {
            let error = UsecaseError::Failure(PublishError::StaleDraft.into());

            let mapped = WasmError::from(error);

            assert_eq!(mapped, WasmError::StaleVault);
        }
    }

    mod when_unconfirmed_publish {
        use super::*;

        #[test]
        fn it_maps_to_internal_with_reload_guidance() {
            let error = UsecaseError::Failure(
                PublishError::Unconfirmed {
                    version: 1,
                    source: std::io::Error::other("timeout").into(),
                }
                .into(),
            );

            let mapped = WasmError::from(error);

            assert_eq!(
                mapped,
                WasmError::Internal(
                    "No peer confirmed the revision. Reload to check before retrying.".to_owned()
                )
            );
        }
    }

    mod when_generic_failure {
        use super::*;

        #[test]
        fn it_maps_to_internal_error() {
            let error =
                UsecaseError::Failure(Box::new(std::io::Error::other("disk error")).into());

            let mapped = WasmError::from(error);

            assert_eq!(mapped, WasmError::Internal("disk error".to_owned()));
        }
    }
}

mod encode_error {
    use super::*;

    mod when_encoding_variants {
        use super::*;

        #[test]
        fn it_serializes_status_code_and_message() {
            let encoded = encode_error(&WasmError::StaleVault);
            let parsed: Value = serde_json::from_str(&encoded).unwrap();

            assert_eq!(parsed["status"], 409);
            assert_eq!(parsed["code"], "stale_vault");
            assert_eq!(
                parsed["message"],
                "Vault changed on the server while you were editing. Reload the latest version before publishing."
            );
        }
    }
}
