use super::*;

fn params(credential: &str, app: &str, name: &str, expiry_hours: Option<u64>) -> DeployTokenParams {
    DeployTokenParams {
        credential: credential.to_owned(),
        app: app.to_owned(),
        name: name.to_owned(),
        expiry_hours,
    }
}

mod when_fly_returns_app_and_token {
    use super::*;

    #[tokio::test]
    async fn it_looks_up_app_id_and_creates_deploy_token() {
        let (sender, captured) = mock_http_sender(vec![
            Ok(ExternalHttpResponse {
                status: 200,
                body: r#"{"data":{"app":{"id":"app-internal-1","organization":{"id":"org-42"}}}}"#
                    .to_owned(),
            }),
            Ok(ExternalHttpResponse {
                status: 200,
                body: r#"{"data":{"createLimitedAccessToken":{"limitedAccessToken":{"id":"tok-new-1","tokenHeader":"FlyV1 fm2_created"}}}}"#
                    .to_owned(),
            }),
        ]);

        let created = create_deploy_token(
            &sender,
            &params("FlyV1 fm2_pat", "my-app", "rotate-1", Some(24)),
        )
        .await
        .unwrap();

        assert_eq!(created.external_id, "tok-new-1");
        assert_eq!(created.secret_value, "FlyV1 fm2_created");

        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].method, "POST");
        assert_eq!(requests[0].url, "https://api.fly.io/graphql");
        assert_eq!(
            requests[0].headers.get("Authorization").map(String::as_str),
            Some("FlyV1 fm2_pat")
        );
        assert_eq!(
            requests[0].headers.get("Content-Type").map(String::as_str),
            Some("application/json")
        );

        let first_body: Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(first_body["variables"]["name"], "my-app");

        let second_body: Value = serde_json::from_str(&requests[1].body).unwrap();
        assert_eq!(second_body["variables"]["name"], "rotate-1");
        assert_eq!(second_body["variables"]["organizationId"], "org-42");
        assert_eq!(second_body["variables"]["profile"], "deploy");
        assert_eq!(
            second_body["variables"]["profileParams"]["app_id"],
            "app-internal-1"
        );
        assert_eq!(second_body["variables"]["expiry"], "24h");
    }

    #[tokio::test]
    async fn it_uses_default_expiry_and_normalizes_bare_macaroon_header() {
        let (sender, captured) = mock_http_sender(vec![
            Ok(ExternalHttpResponse {
                status: 200,
                body: r#"{"data":{"app":{"id":"app-1","organization":{"id":"org-1"}}}}"#.to_owned(),
            }),
            Ok(ExternalHttpResponse {
                status: 200,
                body: r#"{"data":{"createLimitedAccessToken":{"limitedAccessToken":{"id":"tok-2","tokenHeader":"FlyV1 fm2_2"}}}}"#
                    .to_owned(),
            }),
        ]);

        let created = create_deploy_token(
            &sender,
            &params("fm2_bare_token", "my-app", "rotate-2", None),
        )
        .await
        .unwrap();

        assert_eq!(created.external_id, "tok-2");
        let requests = captured.lock().unwrap();
        assert_eq!(
            requests[0].headers.get("Authorization").map(String::as_str),
            Some("FlyV1 fm2_bare_token")
        );
        let second_body: Value = serde_json::from_str(&requests[1].body).unwrap();
        assert_eq!(second_body["variables"]["expiry"], "175200h");
    }

    #[tokio::test]
    async fn it_uses_bearer_for_org_tokens() {
        let (sender, captured) = mock_http_sender(vec![
            Ok(ExternalHttpResponse {
                status: 200,
                body: r#"{"data":{"app":{"id":"app-1","organization":{"id":"org-1"}}}}"#.to_owned(),
            }),
            Ok(ExternalHttpResponse {
                status: 200,
                body: r#"{"data":{"createLimitedAccessToken":{"limitedAccessToken":{"id":"tok-3","tokenHeader":"FlyV1 fm2_3"}}}}"#
                    .to_owned(),
            }),
        ]);

        create_deploy_token(
            &sender,
            &params("fo1_org_token", "my-app", "rotate-3", None),
        )
        .await
        .unwrap();

        let requests = captured.lock().unwrap();
        assert_eq!(
            requests[0].headers.get("Authorization").map(String::as_str),
            Some("Bearer fo1_org_token")
        );
    }
}

mod when_fly_returns_an_error {
    use super::*;

    #[tokio::test]
    async fn it_fails_on_non_2xx_http_status() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 401,
            body: "unauthorized".to_owned(),
        })]);

        let error = create_deploy_token(&sender, &params("fo1_bad", "my-app", "rotate", None))
            .await
            .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider("Fly.io API returned HTTP 401: unauthorized".to_owned())
        );
    }

    #[tokio::test]
    async fn it_fails_when_app_is_missing() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 200,
            body: r#"{"data":{"app":null}}"#.to_owned(),
        })]);

        let error = create_deploy_token(&sender, &params("fo1_pat", "missing-app", "rotate", None))
            .await
            .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider(
                "Fly.io app 'missing-app' was not found or is not accessible with this token."
                    .to_owned()
            )
        );
    }

    #[tokio::test]
    async fn it_fails_when_organization_is_missing() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 200,
            body: r#"{"data":{"app":{"id":"app-1","organization":null}}}"#.to_owned(),
        })]);

        let error = create_deploy_token(&sender, &params("fo1_pat", "my-app", "rotate", None))
            .await
            .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider("Fly.io app 'my-app' has no accessible organization.".to_owned())
        );
    }

    #[tokio::test]
    async fn it_fails_when_data_is_null() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 200,
            body: r#"{"data":null}"#.to_owned(),
        })]);

        let error = create_deploy_token(&sender, &params("fo1_pat", "my-app", "rotate", None))
            .await
            .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider("Fly.io API returned empty data.".to_owned())
        );
    }

    #[tokio::test]
    async fn it_fails_when_created_token_is_null() {
        let (sender, _) = mock_http_sender(vec![
            Ok(ExternalHttpResponse {
                status: 200,
                body: r#"{"data":{"app":{"id":"app-1","organization":{"id":"org-1"}}}}"#.to_owned(),
            }),
            Ok(ExternalHttpResponse {
                status: 200,
                body: r#"{"data":{"createLimitedAccessToken":{"limitedAccessToken":null}}}"#
                    .to_owned(),
            }),
        ]);

        let error = create_deploy_token(&sender, &params("fo1_pat", "my-app", "rotate", None))
            .await
            .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider("Fly.io did not return a created deploy token.".to_owned())
        );
    }
}

mod when_fly_returns_a_large_error_body {
    use super::*;

    #[tokio::test]
    async fn it_truncates_the_body_excerpt() {
        let huge = "x".repeat(2000);
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 502,
            body: huge,
        })]);

        let error = create_deploy_token(&sender, &params("fo1_pat", "my-app", "rotate", None))
            .await
            .unwrap_err();

        let WasmError::Provider(message) = error else {
            panic!("expected provider error");
        };
        assert!(message.starts_with("Fly.io API returned HTTP 502: "));
        assert!(message.ends_with("..."));
        assert!(message.len() < 600);
    }
}
