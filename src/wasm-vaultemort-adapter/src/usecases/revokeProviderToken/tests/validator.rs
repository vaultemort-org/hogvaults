use super::*;

mod when_request_json_is_invalid {
    use super::*;

    #[tokio::test]
    async fn it_returns_bad_request() {
        let result = parse_params(RawParams {
            request_json: "nope".to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await;

        assert!(matches!(result, Err(WasmError::BadRequest(_))));
    }

    #[tokio::test]
    async fn it_rejects_unsupported_provider() {
        let result = parse_params(RawParams {
            request_json: r#"{"provider":"unknown","credential":"pat","external_id":"tok-1"}"#
                .to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await;

        assert!(matches!(result, Err(WasmError::BadRequest(_))));
    }
}

mod when_fly_fields_are_blank {
    use super::*;

    #[tokio::test]
    async fn it_rejects_blank_credential() {
        let result = parse_params(RawParams {
            request_json: r#"{"provider":"fly","credential":"","external_id":"tok-1"}"#.to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await;

        assert!(matches!(result, Err(WasmError::BadRequest(_))));
    }

    #[tokio::test]
    async fn it_rejects_blank_external_id() {
        let result = parse_params(RawParams {
            request_json: r#"{"provider":"fly","credential":"pat","external_id":"  "}"#.to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await;

        assert!(matches!(result, Err(WasmError::BadRequest(_))));
    }
}

mod when_fly_request_is_valid {
    use super::*;

    #[tokio::test]
    async fn it_parses_request() {
        let params = parse_params(RawParams {
            request_json: r#"{"provider":"fly","credential":"pat","external_id":"tok-1"}"#
                .to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await
        .unwrap();

        assert_eq!(
            params.request,
            RevokeTokenParams {
                credential: "pat".to_owned(),
                external_id: "tok-1".to_owned(),
            }
        );
    }
}
