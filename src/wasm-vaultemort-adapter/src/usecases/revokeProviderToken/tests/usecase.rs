use super::*;

mod when_fly_revokes_the_token {
    use super::*;

    #[tokio::test]
    async fn it_returns_ok() {
        let (send, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 200,
            body: r#"{"data":{"deleteLimitedAccessToken":{"token":"tok-1"}}}"#.to_owned(),
        })]);

        let result = revoke_provider_token_usecase(RawParams {
            request_json: r#"{"provider":"fly","credential":"pat","external_id":"tok-1"}"#
                .to_owned(),
            send,
        })
        .await;

        assert_eq!(result, Ok(()));
    }
}

mod when_fly_fails {
    use super::*;

    #[tokio::test]
    async fn it_returns_provider_error() {
        let (send, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 500,
            body: "boom".to_owned(),
        })]);

        let error = revoke_provider_token_usecase(RawParams {
            request_json: r#"{"provider":"fly","credential":"pat","external_id":"tok-1"}"#
                .to_owned(),
            send,
        })
        .await
        .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider("Fly.io API returned HTTP 500: boom".to_owned())
        );
    }
}

mod when_planetscale_revokes_a_credential {
    use super::*;

    #[tokio::test]
    async fn it_returns_ok() {
        let (send, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 204,
            body: String::new(),
        })]);

        let result = revoke_provider_token_usecase(RawParams {
            request_json: r#"{"provider":"planetscale","credential":"id:sec","engine":"postgres","organization":"acme","database":"app","branch":"main","external_id":"role_1","successor":"postgres"}"#
                .to_owned(),
            send,
        })
        .await;

        assert_eq!(result, Ok(()));
    }
}
