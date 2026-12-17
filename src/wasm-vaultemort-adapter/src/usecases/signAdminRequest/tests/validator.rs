use super::*;

mod when_token_is_invalid {
    use super::*;

    #[test]
    fn it_rejects_with_unauthorized() {
        let error = rejection(parse_params(RawParams {
            token: "invalid".to_owned(),
            action: "list_nodes".to_owned(),
            payload: String::new(),
            extra_peers_json: "[]".to_owned(),
        }));

        assert_eq!(
            error,
            WasmError::Unauthorized("Invalid Vaultemort token.".to_owned())
        );
    }
}

mod when_extra_peers_json_is_malformed {
    use super::*;

    #[test]
    fn it_rejects_with_bad_request() {
        let vault = test_vault();

        let error = rejection(parse_params(RawParams {
            token: vault.root_token,
            action: "list_nodes".to_owned(),
            payload: String::new(),
            extra_peers_json: "{not-a-list}".to_owned(),
        }));

        assert!(matches!(error, WasmError::BadRequest(message) if message.starts_with("Invalid peer IDs:")));
    }
}
