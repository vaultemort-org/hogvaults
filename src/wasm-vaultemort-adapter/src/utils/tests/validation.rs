use crate::utils::{test_support::*, validation, wasm_error::WasmError};

mod parse_token {
    use super::*;

    mod when_token_is_valid {
        use super::*;

        #[test]
        fn it_returns_member() {
            let vault = test_vault();

            let result = validation::parse_token(&vault.root_token);

            assert!(result.is_ok());
        }
    }

    mod when_token_is_invalid {
        use super::*;

        #[test]
        fn it_returns_unauthorized() {
            let error = rejection(validation::parse_token("not-a-valid-token"));

            assert_eq!(
                error,
                WasmError::Unauthorized("Invalid Vaultemort token.".to_owned())
            );
        }
    }
}

mod parse_peer_addrs {
    use super::*;

    mod when_json_is_valid {
        use super::*;

        #[test]
        fn it_parses_endpoint_addresses() {
            let vault = test_vault();
            let raw_json = serde_json::to_string(&vec![vault.root_id.clone()]).unwrap();

            let peers = validation::parse_peer_addrs(&raw_json).unwrap();

            assert_eq!(peers.len(), 1);
            assert_eq!(peers[0].id.to_string(), vault.root_id);
        }
    }

    mod when_json_is_malformed {
        use super::*;

        #[test]
        fn it_returns_bad_request() {
            let error = rejection(validation::parse_peer_addrs("not-json"));

            assert!(matches!(
                error,
                WasmError::BadRequest(message) if message.starts_with("Invalid peer IDs:")
            ));
        }
    }

    mod when_peer_id_is_invalid {
        use super::*;

        #[test]
        fn it_returns_bad_request() {
            let error = rejection(validation::parse_peer_addrs(r#"["bad-id"]"#));

            assert!(matches!(
                error,
                WasmError::BadRequest(message) if message.starts_with("Invalid peer ID bad-id:")
            ));
        }
    }
}

mod require_non_blank {
    use super::*;

    mod when_value_is_present {
        use super::*;

        #[test]
        fn it_succeeds() {
            assert_eq!(validation::require_non_blank("ok", "Required."), Ok(()));
        }
    }

    mod when_value_is_blank {
        use super::*;

        #[test]
        fn it_returns_bad_request() {
            let error = rejection(validation::require_non_blank("   ", "Required."));

            assert_eq!(error, WasmError::BadRequest("Required.".to_owned()));
        }
    }
}

mod require_rotation_provider {
    use super::*;

    mod when_provider_is_supported {
        use super::*;

        #[test]
        fn it_succeeds() {
            assert_eq!(validation::require_rotation_provider("fly"), Ok(()));
        }
    }

    mod when_provider_is_unknown {
        use super::*;

        #[test]
        fn it_returns_bad_request() {
            let error = rejection(validation::require_rotation_provider("unknown"));

            assert_eq!(
                error,
                WasmError::BadRequest("Unsupported rotation provider.".to_owned())
            );
        }
    }
}
