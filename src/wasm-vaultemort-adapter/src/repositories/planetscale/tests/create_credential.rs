use super::*;

fn postgres_params() -> CreateCredentialParams {
    CreateCredentialParams {
        credential: "tok_id:tok_secret".to_owned(),
        engine: "postgres".to_owned(),
        organization: "acme".to_owned(),
        database: "app-db".to_owned(),
        branch: "main".to_owned(),
        name: "hogvaults-db-1".to_owned(),
        role: None,
        inherited_roles: vec!["pg_read_all_data".to_owned()],
        ttl_seconds: Some(3600),
        uri_query: None,
    }
}

fn mysql_params() -> CreateCredentialParams {
    CreateCredentialParams {
        credential: "pscale_oauth_tok".to_owned(),
        engine: "mysql".to_owned(),
        organization: "acme".to_owned(),
        database: "app-mysql".to_owned(),
        branch: "main".to_owned(),
        name: "hogvaults-mysql-1".to_owned(),
        role: None,
        inherited_roles: Vec::new(),
        ttl_seconds: None,
        uri_query: None,
    }
}

mod when_creating_postgres_role {
    use super::*;

    #[tokio::test]
    async fn it_posts_to_roles_and_formats_postgresql_uri() {
        let (sender, captured) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 201,
            body: r#"{"id":"role_1","username":"u+1","password":"p@ss/1","access_host_url":"aws.connect.psdb.cloud","database_name":"postgres"}"#.to_owned(),
        })]);

        let created = create_credential(&sender, &postgres_params())
            .await
            .unwrap();

        assert_eq!(created.external_id, "role_1");
        assert_eq!(
            created.secret_value,
            "postgresql://u%2B1:p%40ss%2F1@aws.connect.psdb.cloud/postgres?sslmode=verify-full"
        );

        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "POST");
        assert_eq!(
            requests[0].url,
            "https://api.planetscale.com/v1/organizations/acme/databases/app-db/branches/main/roles"
        );
        assert_eq!(
            requests[0].headers.get("Authorization").map(String::as_str),
            Some("tok_id:tok_secret")
        );
        assert_eq!(
            requests[0].headers.get("Content-Type").map(String::as_str),
            Some("application/json")
        );
        let body: Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(body["name"], "hogvaults-db-1");
        assert_eq!(body["ttl"], 3600);
        assert_eq!(body["inherited_roles"], json!(["pg_read_all_data"]));
    }

    #[tokio::test]
    async fn it_percent_encodes_path_segments_and_uses_custom_query() {
        let (sender, captured) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 201,
            body: r#"{"id":"role_2","username":"u","password":"p","access_host_url":"h.psdb.cloud","database_name":"app"}"#.to_owned(),
        })]);
        let mut params = postgres_params();
        params.organization = "my org/1".to_owned();
        params.branch = "feat/a b".to_owned();
        params.uri_query = Some("?sslmode=require&application_name=web".to_owned());

        let created = create_credential(&sender, &params).await.unwrap();

        assert_eq!(
            created.secret_value,
            "postgresql://u:p@h.psdb.cloud/app?sslmode=require&application_name=web"
        );

        let requests = captured.lock().unwrap();
        assert_eq!(
            requests[0].url,
            "https://api.planetscale.com/v1/organizations/my%20org%2F1/databases/app-db/branches/feat%2Fa%20b/roles"
        );
    }
}

mod when_creating_mysql_password {
    use super::*;

    #[tokio::test]
    async fn it_defaults_role_to_readwriter_and_uses_bearer_auth() {
        let (sender, captured) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 201,
            body: r#"{"id":"pw_1","username":"muser","plain_text":"msecret","access_host_url":"aws.connect.psdb.cloud"}"#.to_owned(),
        })]);

        let created = create_credential(&sender, &mysql_params()).await.unwrap();

        assert_eq!(created.external_id, "pw_1");
        assert_eq!(
            created.secret_value,
            "mysql://muser:msecret@aws.connect.psdb.cloud/app-mysql?sslaccept=strict"
        );

        let requests = captured.lock().unwrap();
        assert_eq!(
            requests[0].url,
            "https://api.planetscale.com/v1/organizations/acme/databases/app-mysql/branches/main/passwords"
        );
        assert_eq!(
            requests[0].headers.get("Authorization").map(String::as_str),
            Some("Bearer pscale_oauth_tok")
        );
        let body: Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(body["role"], "readwriter");
    }

    #[tokio::test]
    async fn it_uses_custom_role_and_uri_query() {
        let (sender, captured) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 201,
            body: r#"{"id":"pw_2","username":"ro","plain_text":"secret","access_host_url":"aws.connect.psdb.cloud"}"#.to_owned(),
        })]);
        let mut params = mysql_params();
        params.role = Some("reader".to_owned());
        params.uri_query = Some("sslaccept=strict&charset=utf8mb4".to_owned());

        let created = create_credential(&sender, &params).await.unwrap();

        assert_eq!(
            created.secret_value,
            "mysql://ro:secret@aws.connect.psdb.cloud/app-mysql?sslaccept=strict&charset=utf8mb4"
        );

        let requests = captured.lock().unwrap();
        let body: Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(body["role"], "reader");
    }
}

mod when_planetscale_returns_an_error {
    use super::*;

    #[tokio::test]
    async fn it_surfaces_api_message_on_non_2xx() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 403,
            body: r#"{"code":"forbidden","message":"Insufficient permissions"}"#.to_owned(),
        })]);

        let error = create_credential(&sender, &postgres_params())
            .await
            .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider(
                "PlanetScale API error (HTTP 403): Insufficient permissions".to_owned()
            )
        );
    }

    #[tokio::test]
    async fn it_rejects_empty_plaintext_password() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 201,
            body: r#"{"id":"pw_1","username":"muser","plain_text":"","access_host_url":"aws.connect.psdb.cloud"}"#.to_owned(),
        })]);

        let error = create_credential(&sender, &mysql_params())
            .await
            .unwrap_err();

        assert!(matches!(error, WasmError::Provider(_)));
    }

    #[tokio::test]
    async fn it_truncates_large_error_bodies() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 502,
            body: "x".repeat(2000),
        })]);

        let error = create_credential(&sender, &postgres_params())
            .await
            .unwrap_err();

        let WasmError::Provider(message) = error else {
            panic!("expected provider error");
        };
        assert!(message.ends_with("..."));
        assert!(message.len() < 600);
    }
}
