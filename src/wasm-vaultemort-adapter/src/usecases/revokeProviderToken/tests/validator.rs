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

mod when_planetscale_fields_are_invalid {
    use super::*;

    #[tokio::test]
    async fn it_rejects_blank_fields_and_invalid_engine() {
        let cases = [
            r#"{"provider":"planetscale","credential":"","engine":"postgres","organization":"o","database":"d","branch":"main","external_id":"id1"}"#,
            r#"{"provider":"planetscale","credential":"id:s","engine":"bad","organization":"o","database":"d","branch":"main","external_id":"id1"}"#,
            r#"{"provider":"planetscale","credential":"id:s","engine":"postgres","organization":"","database":"d","branch":"main","external_id":"id1"}"#,
            r#"{"provider":"planetscale","credential":"id:s","engine":"postgres","organization":"o","database":"","branch":"main","external_id":"id1"}"#,
            r#"{"provider":"planetscale","credential":"id:s","engine":"postgres","organization":"o","database":"d","branch":"","external_id":"id1"}"#,
            r#"{"provider":"planetscale","credential":"id:s","engine":"postgres","organization":"o","database":"d","branch":"main","external_id":""}"#,
        ];

        for json in cases {
            let result = parse_params(RawParams {
                request_json: json.to_owned(),
                send: mock_http_sender(vec![]).0,
            })
            .await;

            assert!(
                matches!(result, Err(WasmError::BadRequest(_))),
                "expected BadRequest for {json}"
            );
        }
    }
}

mod when_request_is_valid {
    use super::*;

    #[tokio::test]
    async fn it_resolves_fly_provider() {
        let raw = r#"{"provider":"fly","credential":"pat","external_id":"tok-1"}"#;

        let params = parse_params(RawParams {
            request_json: raw.to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await
        .unwrap();

        assert_eq!(params.provider.id, "fly");
        assert_eq!(params.request_json, raw);
    }

    #[tokio::test]
    async fn it_resolves_planetscale_provider() {
        let raw = r#"{"provider":"planetscale","credential":"id:sec","engine":"mysql","organization":"acme","database":"app","branch":"main","external_id":"pw_1"}"#;

        let params = parse_params(RawParams {
            request_json: raw.to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await
        .unwrap();

        assert_eq!(params.provider.id, "planetscale");
        assert_eq!(params.request_json, raw);
    }
}
