use super::*;

fn postgres_revoke() -> RevokeCredentialParams {
    RevokeCredentialParams {
        credential: "tok_id:tok_secret".to_owned(),
        engine: "postgres".to_owned(),
        organization: "acme".to_owned(),
        database: "app-db".to_owned(),
        branch: "main".to_owned(),
        external_id: "role/1".to_owned(),
        successor: Some("postgres".to_owned()),
    }
}

fn mysql_revoke() -> RevokeCredentialParams {
    RevokeCredentialParams {
        credential: "tok_id:tok_secret".to_owned(),
        engine: "mysql".to_owned(),
        organization: "acme".to_owned(),
        database: "app-mysql".to_owned(),
        branch: "main".to_owned(),
        external_id: "pw_1".to_owned(),
        successor: None,
    }
}

mod when_revoking_a_credential {
    use super::*;

    #[tokio::test]
    async fn it_sends_successor_json_body_for_postgres_and_encodes_id() {
        let (sender, captured) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 204,
            body: String::new(),
        })]);

        revoke_credential(&sender, &postgres_revoke())
            .await
            .unwrap();

        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(
            requests[0].url,
            "https://api.planetscale.com/v1/organizations/acme/databases/app-db/branches/main/roles/role%2F1"
        );
        assert_eq!(
            requests[0].headers.get("Content-Type").map(String::as_str),
            Some("application/json")
        );
        let body: Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(body, json!({ "successor": "postgres" }));
    }

    #[tokio::test]
    async fn it_deletes_mysql_password_without_body() {
        let (sender, captured) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 204,
            body: String::new(),
        })]);

        revoke_credential(&sender, &mysql_revoke()).await.unwrap();

        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].url,
            "https://api.planetscale.com/v1/organizations/acme/databases/app-mysql/branches/main/passwords/pw_1"
        );
        assert!(requests[0].body.is_empty());
        assert!(!requests[0].headers.contains_key("Content-Type"));
    }
}

mod when_planetscale_returns_404 {
    use super::*;

    #[tokio::test]
    async fn it_treats_not_found_as_success_only_when_branch_exists() {
        let (sender, captured) = mock_http_sender(vec![
            Ok(ExternalHttpResponse {
                status: 404,
                body: r#"{"code":"not_found","message":"Role not found"}"#.to_owned(),
            }),
            Ok(ExternalHttpResponse {
                status: 200,
                body: r#"{"name":"main"}"#.to_owned(),
            }),
        ]);

        let result = revoke_credential(&sender, &postgres_revoke()).await;

        assert_eq!(result, Ok(()));

        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[1].method, "GET");
        assert_eq!(
            requests[1].url,
            "https://api.planetscale.com/v1/organizations/acme/databases/app-db/branches/main"
        );
    }

    #[tokio::test]
    async fn it_fails_with_branch_verification_error_when_branch_is_missing_or_inaccessible() {
        let (sender, _) = mock_http_sender(vec![
            Ok(ExternalHttpResponse {
                status: 404,
                body: r#"{"code":"not_found","message":"Role not found"}"#.to_owned(),
            }),
            Ok(ExternalHttpResponse {
                status: 404,
                body: r#"{"code":"not_found","message":"Branch not found"}"#.to_owned(),
            }),
        ]);

        let error = revoke_credential(&sender, &postgres_revoke())
            .await
            .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider(
                "PlanetScale credential not found and branch 'acme/app-db/main' could not be verified (check target config and branch read permission)."
                    .to_owned()
            )
        );
    }

    #[tokio::test]
    async fn it_fails_when_branch_verification_hits_transport_error() {
        let (sender, _) = mock_http_sender(vec![
            Ok(ExternalHttpResponse {
                status: 404,
                body: r#"{"code":"not_found","message":"Role not found"}"#.to_owned(),
            }),
            Err(WasmError::Provider("upstream timed out".to_owned())),
        ]);

        let error = revoke_credential(&sender, &postgres_revoke())
            .await
            .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider(
                "PlanetScale credential not found and branch 'acme/app-db/main' could not be verified (check target config and branch read permission)."
                    .to_owned()
            )
        );
    }

    #[tokio::test]
    async fn it_fails_without_branch_check_when_404_code_is_not_not_found() {
        let (sender, captured) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 404,
            body: r#"{"code":"route_not_found","message":"Unknown endpoint"}"#.to_owned(),
        })]);

        let error = revoke_credential(&sender, &postgres_revoke())
            .await
            .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider("PlanetScale API error (HTTP 404): Unknown endpoint".to_owned())
        );

        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 1);
    }
}

mod when_planetscale_returns_an_error {
    use super::*;

    #[tokio::test]
    async fn it_surfaces_non_404_errors() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 403,
            body: r#"{"code":"forbidden","message":"Missing delete permission"}"#.to_owned(),
        })]);

        let error = revoke_credential(&sender, &postgres_revoke())
            .await
            .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider(
                "PlanetScale API error (HTTP 403): Missing delete permission".to_owned()
            )
        );
    }
}
