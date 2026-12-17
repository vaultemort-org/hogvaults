use super::*;

mod when_token_is_invalid {
    use super::*;

    #[tokio::test]
    async fn it_rejects_with_unauthorized() {
        let error = rejection(
            parse_params(RawParams {
                token: "invalid".to_owned(),
                peer_ids_json: "[]".to_owned(),
            })
            .await,
        );

        assert_eq!(
            error,
            WasmError::Unauthorized("Invalid Vaultemort token.".to_owned())
        );
    }
}

mod when_peer_ids_json_is_malformed {
    use super::*;

    #[tokio::test]
    async fn it_rejects_with_bad_request() {
        let vault = test_vault();

        let error = rejection(
            parse_params(RawParams {
                token: vault.root_token,
                peer_ids_json: "not-json".to_owned(),
            })
            .await,
        );

        assert!(matches!(error, WasmError::BadRequest(message) if message.starts_with("Invalid peer IDs:")));
    }
}

mod when_params_are_valid {
    use super::*;

    #[tokio::test]
    async fn it_parses_member_and_peers() {
        let vault = test_vault();
        let peer_ids_json = serde_json::to_string(&vec![vault.root_id.clone()]).unwrap();

        let params = parse_params(RawParams {
            token: vault.root_token,
            peer_ids_json,
        })
        .await
        .unwrap();

        assert_eq!(params.peers.len(), 1);
        assert_eq!(params.peers[0].id.to_string(), vault.root_id);
    }
}
