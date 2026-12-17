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

            assert!(matches!(error, WasmError::BadRequest(message) if message.starts_with("Invalid peer IDs:")));
        }
    }

    mod when_peer_id_is_invalid {
        use super::*;

        #[test]
        fn it_returns_bad_request() {
            let error = rejection(validation::parse_peer_addrs(r#"["bad-id"]"#));

            assert!(matches!(error, WasmError::BadRequest(message) if message.starts_with("Invalid peer ID bad-id:")));
        }
    }
}

mod token_fields {
    use super::*;

    mod when_token_has_no_peers {
        use super::*;

        #[test]
        fn it_extracts_root_topic_and_empty_peers() {
            let token = "root123.topic456.secret789";

            assert_eq!(validation::token_root(token), "root123");
            assert_eq!(validation::token_topic(token), "topic456");
            assert!(validation::token_peer_ids(token).is_empty());
        }
    }

    mod when_token_has_peers {
        use super::*;

        #[test]
        fn it_extracts_all_middle_peer_segments() {
            let token = "root123.peerA.peerB.topic456.secret789";

            assert_eq!(validation::token_root(token), "root123");
            assert_eq!(validation::token_topic(token), "topic456");
            assert_eq!(
                validation::token_peer_ids(token),
                vec!["peerA".to_owned(), "peerB".to_owned()]
            );
        }
    }

    mod when_token_has_fewer_than_three_segments {
        use super::*;

        #[test]
        fn it_returns_empty_peers() {
            assert!(validation::token_peer_ids("only.two").is_empty());
            assert!(validation::token_peer_ids("single").is_empty());
        }
    }
}
