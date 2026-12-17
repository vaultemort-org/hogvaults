use super::*;

mod when_token_is_invalid {
    use super::*;

    #[tokio::test]
    async fn it_rejects_with_unauthorized() {
        let error = rejection(
            parse_params(RawParams {
                token: "invalid".to_owned(),
                peer_with_admin: false,
                peer_with_persistent_nodes: false,
                persistent_node_ids_json: "[]".to_owned(),
            })
            .await,
        );

        assert_eq!(
            error,
            WasmError::Unauthorized("Invalid Vaultemort token.".to_owned())
        );
    }
}

mod when_persistent_node_ids_json_is_malformed {
    use super::*;

    #[tokio::test]
    async fn it_rejects_with_bad_request() {
        let vault = test_vault();

        let error = rejection(
            parse_params(RawParams {
                token: vault.root_token,
                peer_with_admin: false,
                peer_with_persistent_nodes: true,
                persistent_node_ids_json: "bad-json".to_owned(),
            })
            .await,
        );

        assert!(matches!(
            error,
            WasmError::BadRequest(message) if message.starts_with("Invalid persistent node IDs:")
        ));
    }
}

mod when_persistent_node_id_is_invalid {
    use super::*;

    #[tokio::test]
    async fn it_rejects_with_bad_request() {
        let vault = test_vault();

        let error = rejection(
            parse_params(RawParams {
                token: vault.root_token,
                peer_with_admin: false,
                peer_with_persistent_nodes: true,
                persistent_node_ids_json: r#"["not-a-peer-id"]"#.to_owned(),
            })
            .await,
        );

        assert!(matches!(
            error,
            WasmError::BadRequest(message) if message.starts_with("Invalid peer ID not-a-peer-id:")
        ));
    }
}

mod when_peer_with_persistent_nodes_is_false {
    use super::*;

    #[tokio::test]
    async fn it_ignores_persistent_node_ids_json() {
        let vault = test_vault();

        let params = parse_params(RawParams {
            token: vault.root_token,
            peer_with_admin: true,
            peer_with_persistent_nodes: false,
            persistent_node_ids_json: "ignored-invalid-json".to_owned(),
        })
        .await
        .unwrap();

        assert_eq!(params.peers.len(), 1);
        assert_eq!(params.peers[0].id.to_string(), vault.root_id);
    }
}
