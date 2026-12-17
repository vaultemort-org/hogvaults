use super::*;

mod when_token_is_invalid {
    use super::*;

    #[tokio::test]
    async fn it_rejects_with_unauthorized() {
        let error = rejection(
            parse_params(RawParams {
                token: "invalid".to_owned(),
                peer_ids_json: "[]".to_owned(),
                expected_admins_version: 0,
                expected_version: 0,
                operations_json: r#"[{"type":"set","path":"/a","value":"b"}]"#.to_owned(),
            })
            .await,
        );

        assert_eq!(
            error,
            WasmError::Unauthorized("Invalid Vaultemort token.".to_owned())
        );
    }
}

mod when_operations_json_is_malformed {
    use super::*;

    #[tokio::test]
    async fn it_rejects_with_bad_request() {
        let vault = test_vault();

        let error = rejection(
            parse_params(RawParams {
                token: vault.root_token,
                peer_ids_json: "[]".to_owned(),
                expected_admins_version: 0,
                expected_version: 0,
                operations_json: "not-json".to_owned(),
            })
            .await,
        );

        assert!(matches!(
            error,
            WasmError::BadRequest(message) if message.starts_with("Invalid operations payload:")
        ));
    }
}

mod when_operations_list_is_empty {
    use super::*;

    #[tokio::test]
    async fn it_rejects_with_bad_request() {
        let vault = test_vault();

        let error = rejection(
            parse_params(RawParams {
                token: vault.root_token,
                peer_ids_json: "[]".to_owned(),
                expected_admins_version: 0,
                expected_version: 0,
                operations_json: "[]".to_owned(),
            })
            .await,
        );

        assert_eq!(
            error,
            WasmError::BadRequest("At least one change is required.".to_owned())
        );
    }
}

mod when_peer_ids_json_is_invalid {
    use super::*;

    #[tokio::test]
    async fn it_rejects_with_bad_request() {
        let vault = test_vault();

        let error = rejection(
            parse_params(RawParams {
                token: vault.root_token,
                peer_ids_json: r#"["bad-peer"]"#.to_owned(),
                expected_admins_version: 0,
                expected_version: 0,
                operations_json: r#"[{"type":"set","path":"/a","value":"b"}]"#.to_owned(),
            })
            .await,
        );

        assert!(matches!(
            error,
            WasmError::BadRequest(message) if message.starts_with("Invalid peer ID bad-peer:")
        ));
    }
}
