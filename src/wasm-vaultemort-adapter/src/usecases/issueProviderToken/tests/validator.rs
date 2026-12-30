use super::*;

mod when_request_json_is_invalid {
    use super::*;

    #[tokio::test]
    async fn it_returns_bad_request() {
        let result = parse_params(RawParams {
            request_json: "{not-json".to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await;

        assert!(matches!(result, Err(WasmError::BadRequest(_))));
    }

    #[tokio::test]
    async fn it_rejects_unsupported_provider() {
        let result = parse_params(RawParams {
            request_json: r#"{"provider":"unknown","credential":"pat","app":"a","name":"n"}"#
                .to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await;

        assert!(matches!(result, Err(WasmError::BadRequest(_))));
    }
}

mod when_fly_fields_are_blank_or_zero {
    use super::*;

    #[tokio::test]
    async fn it_rejects_blank_credential() {
        let result = parse_params(RawParams {
            request_json: r#"{"provider":"fly","credential":"  ","app":"a","name":"n"}"#
                .to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await;

        assert!(matches!(result, Err(WasmError::BadRequest(_))));
    }

    #[tokio::test]
    async fn it_rejects_blank_app() {
        let result = parse_params(RawParams {
            request_json: r#"{"provider":"fly","credential":"pat","app":"","name":"n"}"#
                .to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await;

        assert!(matches!(result, Err(WasmError::BadRequest(_))));
    }

    #[tokio::test]
    async fn it_rejects_blank_name() {
        let result = parse_params(RawParams {
            request_json: r#"{"provider":"fly","credential":"pat","app":"a","name":" "}"#
                .to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await;

        assert!(matches!(result, Err(WasmError::BadRequest(_))));
    }

    #[tokio::test]
    async fn it_rejects_zero_expiry_hours() {
        let result = parse_params(RawParams {
            request_json:
                r#"{"provider":"fly","credential":"pat","app":"a","name":"n","expiry_hours":0}"#
                    .to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await;

        assert!(matches!(result, Err(WasmError::BadRequest(_))));
    }
}

mod when_fly_request_is_valid {
    use super::*;

    #[tokio::test]
    async fn it_parses_request_without_normalizing_fields() {
        let params = parse_params(RawParams {
            request_json:
                r#"{"provider":"fly","credential":"fo1_pat","app":"hogvaults","name":"rot-1","expiry_hours":12}"#
                    .to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await
        .unwrap();

        assert_eq!(
            params.request,
            DeployTokenParams {
                credential: "fo1_pat".to_owned(),
                app: "hogvaults".to_owned(),
                name: "rot-1".to_owned(),
                expiry_hours: Some(12),
            }
        );
    }
}
