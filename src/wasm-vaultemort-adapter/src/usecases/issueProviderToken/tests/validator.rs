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
            request_json: r#"{"provider":"fly","credential":"  ","app":"a","name":"n"}"#.to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await;

        assert!(matches!(result, Err(WasmError::BadRequest(_))));
    }

    #[tokio::test]
    async fn it_rejects_blank_app() {
        let result = parse_params(RawParams {
            request_json: r#"{"provider":"fly","credential":"pat","app":"","name":"n"}"#.to_owned(),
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

mod when_planetscale_fields_are_invalid {
    use super::*;

    #[tokio::test]
    async fn it_rejects_blank_required_fields_and_invalid_engine_role_or_query() {
        let cases = [
            r#"{"provider":"planetscale","credential":"","engine":"postgres","organization":"o","database":"d","branch":"main","name":"n"}"#,
            r#"{"provider":"planetscale","credential":"t:s","engine":"sqlite","organization":"o","database":"d","branch":"main","name":"n"}"#,
            r#"{"provider":"planetscale","credential":"t:s","engine":"postgres","organization":"","database":"d","branch":"main","name":"n"}"#,
            r#"{"provider":"planetscale","credential":"t:s","engine":"postgres","organization":"o","database":"","branch":"main","name":"n"}"#,
            r#"{"provider":"planetscale","credential":"t:s","engine":"postgres","organization":"o","database":"d","branch":"","name":"n"}"#,
            r#"{"provider":"planetscale","credential":"t:s","engine":"postgres","organization":"o","database":"d","branch":"main","name":""}"#,
            r#"{"provider":"planetscale","credential":"t:s","engine":"mysql","organization":"o","database":"d","branch":"main","name":"n","role":"superadmin"}"#,
            r#"{"provider":"planetscale","credential":"t:s","engine":"postgres","organization":"o","database":"d","branch":"main","name":"n","ttl_seconds":0}"#,
            r#"{"provider":"planetscale","credential":"t:s","engine":"postgres","organization":"o","database":"d","branch":"main","name":"n","uri_query":"a=1 #bad"}"#,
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
    async fn it_resolves_fly_provider_and_preserves_request_json() {
        let raw = r#"{"provider":"fly","credential":"fo1_pat","app":"hogvaults","name":"rot-1","expiry_hours":12}"#;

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
    async fn it_resolves_planetscale_postgres_provider() {
        let raw = r#"{"provider":"planetscale","credential":"id:sec","engine":"postgres","organization":"acme","database":"app","branch":"main","name":"rot-1","inherited_roles":["pg_read_all_data"],"ttl_seconds":600}"#;

        let params = parse_params(RawParams {
            request_json: raw.to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await
        .unwrap();

        assert_eq!(params.provider.id, "planetscale");
        assert_eq!(params.request_json, raw);
    }

    #[tokio::test]
    async fn it_resolves_planetscale_mysql_provider_with_allowed_role() {
        let raw = r#"{"provider":"planetscale","credential":"id:sec","engine":"mysql","organization":"acme","database":"app","branch":"main","name":"rot-2","role":"reader"}"#;

        let params = parse_params(RawParams {
            request_json: raw.to_owned(),
            send: mock_http_sender(vec![]).0,
        })
        .await
        .unwrap();

        assert_eq!(params.provider.id, "planetscale");
    }
}
