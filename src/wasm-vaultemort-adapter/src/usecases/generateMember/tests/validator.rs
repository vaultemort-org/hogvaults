use super::*;

mod when_token_is_invalid {
    use super::*;

    #[test]
    fn it_rejects_with_unauthorized() {
        let error = rejection(parse_params(RawParams {
            token: "invalid".to_owned(),
            peer_with_admin: false,
            peer_with_persistent_nodes: false,
            persistent_node_ids_json: "[]".to_owned(),
        }));

        assert_eq!(
            error,
            WasmError::Unauthorized("Invalid Vaultemort token.".to_owned())
        );
    }
}

mod when_persistent_node_ids_json_is_malformed {
    use super::*;

    #[test]
    fn it_rejects_with_bad_request() {
        let vault = test_vault();

        let error = rejection(parse_params(RawParams {
            token: vault.root_token,
            peer_with_admin: false,
            peer_with_persistent_nodes: true,
            persistent_node_ids_json: "bad-json".to_owned(),
        }));

        assert!(matches!(
            error,
            WasmError::BadRequest(message) if message.starts_with("Invalid persistent node IDs:")
        ));
    }
}

mod when_persistent_node_id_is_invalid {
    use super::*;

    #[test]
    fn it_rejects_with_bad_request() {
        let vault = test_vault();

        let error = rejection(parse_params(RawParams {
            token: vault.root_token,
            peer_with_admin: false,
            peer_with_persistent_nodes: true,
            persistent_node_ids_json: r#"["not-a-peer-id"]"#.to_owned(),
        }));

        assert!(matches!(
            error,
            WasmError::BadRequest(message) if message.starts_with("Invalid peer ID not-a-peer-id:")
        ));
    }
}

mod when_peer_with_persistent_nodes_is_false {
    use super::*;

    #[test]
    fn it_ignores_persistent_node_ids_json() {
        let vault = test_vault();

        let params = parse_params(RawParams {
            token: vault.root_token,
            peer_with_admin: true,
            peer_with_persistent_nodes: false,
            persistent_node_ids_json: "ignored-invalid-json".to_owned(),
        })
        .unwrap();

        assert!(params.peer_with_admin);
        assert!(params.persistent_node_peers.is_empty());
    }
}
