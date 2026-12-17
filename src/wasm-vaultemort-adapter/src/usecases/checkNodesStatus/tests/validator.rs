use super::*;

mod when_token_is_invalid {
    use super::*;

    #[test]
    fn it_rejects_with_unauthorized() {
        let error = rejection(parse_params(RawParams {
            token: "invalid".to_owned(),
            node_ids_json: "[]".to_owned(),
        }));

        assert_eq!(
            error,
            WasmError::Unauthorized("Invalid Vaultemort token.".to_owned())
        );
    }
}

mod when_node_ids_json_is_invalid {
    use super::*;

    #[test]
    fn it_rejects_with_bad_request() {
        let vault = test_vault();

        let error = rejection(parse_params(RawParams {
            token: vault.root_token,
            node_ids_json: r#"["bad-node"]"#.to_owned(),
        }));

        assert!(matches!(
            error,
            WasmError::BadRequest(message) if message.starts_with("Invalid peer ID bad-node:")
        ));
    }
}

mod when_params_are_valid {
    use super::*;

    #[test]
    fn it_parses_member_and_node_peers() {
        let vault = test_vault();
        let node_ids_json = serde_json::to_string(&vec![vault.root_id.clone()]).unwrap();

        let params = parse_params(RawParams {
            token: vault.root_token,
            node_ids_json,
        })
        .unwrap();

        assert_eq!(params.peers.len(), 1);
        assert_eq!(params.peers[0].id.to_string(), vault.root_id);
    }
}
