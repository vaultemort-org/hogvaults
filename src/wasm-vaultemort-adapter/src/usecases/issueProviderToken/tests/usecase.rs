use super::*;

mod when_fly_issues_a_token {
    use super::*;

    #[tokio::test]
    async fn it_returns_the_issued_token() {
        let (send, _) = mock_http_sender(vec![
            Ok(ExternalHttpResponse {
                status: 200,
                body: r#"{"data":{"app":{"id":"app-1","organization":{"id":"org-1"}}}}"#.to_owned(),
            }),
            Ok(ExternalHttpResponse {
                status: 200,
                body: r#"{"data":{"createLimitedAccessToken":{"limitedAccessToken":{"id":"tok-1","tokenHeader":"FlyV1 fm2_tok"}}}}"#
                    .to_owned(),
            }),
        ]);

        let issued = issue_provider_token_usecase(RawParams {
            request_json:
                r#"{"provider":"fly","credential":"fo1_pat","app":"hogvaults","name":"rot-1"}"#
                    .to_owned(),
            send,
        })
        .await
        .unwrap();

        assert_eq!(
            issued,
            IssuedToken {
                secret_value: "FlyV1 fm2_tok".to_owned(),
                external_id: "tok-1".to_owned(),
            }
        );
    }
}

mod when_transport_fails {
    use super::*;

    #[tokio::test]
    async fn it_propagates_provider_error() {
        let (send, _) = mock_http_sender(vec![Err(WasmError::Provider(
            "Proxy unreachable.".to_owned(),
        ))]);

        let error = issue_provider_token_usecase(RawParams {
            request_json:
                r#"{"provider":"fly","credential":"fo1_pat","app":"hogvaults","name":"rot-1"}"#
                    .to_owned(),
            send,
        })
        .await
        .unwrap_err();

        assert_eq!(error, WasmError::Provider("Proxy unreachable.".to_owned()));
    }
}
