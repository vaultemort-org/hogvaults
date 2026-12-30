use super::*;

fn sample_request() -> ExternalHttpRequest {
    let mut headers = BTreeMap::new();
    headers.insert("Authorization".to_owned(), "FlyV1 fm2_pat".to_owned());
    headers.insert("Content-Type".to_owned(), "application/json".to_owned());

    ExternalHttpRequest {
        method: "POST".to_owned(),
        url: "https://api.fly.io/graphql".to_owned(),
        headers,
        body: r#"{"query":"{}"}"#.to_owned(),
    }
}

mod when_auth_is_missing_or_invalid {
    use super::*;

    #[tokio::test]
    async fn it_rejects_missing_auth() {
        let volume = volume();

        let result = parse_params(RawParams {
            auth: None,
            network: volume.network,
            agents: volume.agents,
            request: sample_request(),
        })
        .await;

        assert!(matches!(result, Err(ApiError::Unauthorized(_))));
    }

    #[tokio::test]
    async fn it_rejects_tampered_body() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let signed_request = sample_request();
        let auth = sign_proxy_auth(&volume.root_token, &signed_request);
        let mut tampered = signed_request;
        tampered.body = r#"{"query":"tampered"}"#.to_owned();

        let result = parse_params(RawParams {
            auth: Some(auth),
            network: volume.network,
            agents: volume.agents,
            request: tampered,
        })
        .await;

        assert!(matches!(result, Err(ApiError::Unauthorized(_))));

        stop_agent(peer).await;
    }

    #[tokio::test]
    async fn it_rejects_wrong_action() {
        let volume = volume();
        let request = sample_request();
        let auth = sign_admin_auth(
            &volume.root_token,
            "wrong_action",
            "6f060ecdefa53908ed1502ff4fdf3eebb57d5474777c64765bde29a07f7f0375",
        );

        let result = parse_params(RawParams {
            auth: Some(auth),
            network: volume.network,
            agents: volume.agents,
            request,
        })
        .await;

        assert!(matches!(result, Err(ApiError::Unauthorized(_))));
    }

    #[tokio::test]
    async fn it_rejects_non_admin_signer() {
        let mut volume = volume();
        let regular_member = member(&volume).await;
        let peer = online_vault(&mut volume).await;
        let request = sample_request();
        let auth = sign_proxy_auth(&regular_member.token, &request);

        let result = parse_params(RawParams {
            auth: Some(auth),
            network: volume.network,
            agents: volume.agents,
            request,
        })
        .await;

        assert!(matches!(result, Err(ApiError::Unauthorized(_))));

        stop_agent(peer).await;
    }
}

mod when_request_fields_are_disallowed {
    use super::*;

    #[tokio::test]
    async fn it_rejects_non_https_and_disallowed_hosts_and_ssrf_targets() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;

        let bad_urls = [
            "http://api.fly.io/graphql",
            "https://evil.example/graphql",
            "https://127.0.0.1/graphql",
            "https://169.254.169.254/latest/meta-data/",
            "https://user:pass@api.fly.io/graphql",
            "https://api.fly.io:8443/graphql",
            "https://api.fly.io.evil.com/graphql",
        ];

        for bad_url in bad_urls {
            let mut request = sample_request();
            request.url = bad_url.to_owned();
            let auth = sign_proxy_auth(&volume.root_token, &request);

            let result = parse_params(RawParams {
                auth: Some(auth),
                network: volume.network.clone(),
                agents: volume.agents.clone(),
                request,
            })
            .await;

            assert!(
                matches!(result, Err(ApiError::BadRequest(_))),
                "expected BadRequest for {bad_url}"
            );
        }

        stop_agent(peer).await;
    }

    #[tokio::test]
    async fn it_rejects_disallowed_method() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let mut request = sample_request();
        request.method = "TRACE".to_owned();
        let auth = sign_proxy_auth(&volume.root_token, &request);

        let result = parse_params(RawParams {
            auth: Some(auth),
            network: volume.network,
            agents: volume.agents,
            request,
        })
        .await;

        assert!(matches!(result, Err(ApiError::BadRequest(_))));

        stop_agent(peer).await;
    }

    #[tokio::test]
    async fn it_rejects_forbidden_headers() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let mut request = sample_request();
        request
            .headers
            .insert("Host".to_owned(), "169.254.169.254".to_owned());
        let auth = sign_proxy_auth(&volume.root_token, &request);

        let result = parse_params(RawParams {
            auth: Some(auth),
            network: volume.network,
            agents: volume.agents,
            request,
        })
        .await;

        assert!(matches!(result, Err(ApiError::BadRequest(_))));

        stop_agent(peer).await;
    }

    #[tokio::test]
    async fn it_rejects_duplicate_case_insensitive_headers() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let mut request = sample_request();
        request
            .headers
            .insert("authorization".to_owned(), "Bearer second".to_owned());
        let auth = sign_proxy_auth(&volume.root_token, &request);

        let result = parse_params(RawParams {
            auth: Some(auth),
            network: volume.network,
            agents: volume.agents,
            request,
        })
        .await;

        assert!(matches!(result, Err(ApiError::BadRequest(_))));

        stop_agent(peer).await;
    }
}

mod when_request_is_valid {
    use super::*;

    #[tokio::test]
    async fn it_accepts_known_answer_signature_regardless_of_header_casing() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let mut headers = BTreeMap::new();
        headers.insert("content-type".to_owned(), "application/json".to_owned());
        headers.insert("authorization".to_owned(), "FlyV1 fm2_pat".to_owned());
        let request = ExternalHttpRequest {
            headers,
            ..sample_request()
        };
        // Verified against Node crypto.createHash('sha256') using the identical TS framing.
        let auth = sign_admin_auth(
            &volume.root_token,
            "proxy_external_request",
            "6f060ecdefa53908ed1502ff4fdf3eebb57d5474777c64765bde29a07f7f0375",
        );

        let result = parse_params(RawParams {
            auth: Some(auth),
            network: volume.network,
            agents: volume.agents,
            request,
        })
        .await;

        assert!(result.is_ok());

        stop_agent(peer).await;
    }

    #[tokio::test]
    async fn it_accepts_explicit_port_443() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let mut request = sample_request();
        request.url = "https://api.fly.io:443/graphql".to_owned();
        let auth = sign_proxy_auth(&volume.root_token, &request);

        let result = parse_params(RawParams {
            auth: Some(auth),
            network: volume.network,
            agents: volume.agents,
            request,
        })
        .await;

        assert!(result.is_ok());

        stop_agent(peer).await;
    }
}

mod when_request_targets_planetscale {
    use super::*;

    #[tokio::test]
    async fn it_accepts_planetscale_api_host() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let mut request = sample_request();
        request.url =
            "https://api.planetscale.com/v1/organizations/acme/databases/app/branches/main/roles"
                .to_owned();
        let auth = sign_proxy_auth(&volume.root_token, &request);

        let result = parse_params(RawParams {
            auth: Some(auth),
            network: volume.network,
            agents: volume.agents,
            request,
        })
        .await;

        assert!(result.is_ok());

        stop_agent(peer).await;
    }
}
