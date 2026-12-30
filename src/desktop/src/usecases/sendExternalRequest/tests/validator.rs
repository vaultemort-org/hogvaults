use super::*;

fn sample_request() -> ExternalHttpRequest {
    let mut headers = BTreeMap::new();
    headers.insert("Authorization".to_owned(), "FlyV1 fm2_pat".to_owned());
    headers.insert("Content-Type".to_owned(), "application/json".to_owned());

    ExternalHttpRequest {
        method: "POST".to_owned(),
        url: "https://api.fly.io/graphql".to_owned(),
        headers,
        body: "{}".to_owned(),
    }
}

mod when_request_is_disallowed {
    use super::*;

    #[tokio::test]
    async fn it_rejects_non_https_and_non_allowlisted_hosts() {
        for (bad_url, expected) in [
            ("http://api.fly.io/graphql", "must use https"),
            ("https://evil.example/graphql", "is not allowed"),
            ("https://127.0.0.1/graphql", "is not allowed"),
            (
                "https://169.254.169.254/latest/meta-data/",
                "is not allowed",
            ),
            ("https://api.fly.io.evil.com/graphql", "is not allowed"),
            ("https://user:pass@api.fly.io/graphql", "credentials"),
            ("https://api.fly.io:8443/graphql", "port is not allowed"),
        ] {
            let mut request = sample_request();
            request.url = bad_url.to_owned();

            let error = parse_params(RawParams { request })
                .await
                .err()
                .unwrap_or_else(|| panic!("expected error for {bad_url}"));

            assert!(
                error.contains(expected),
                "unexpected error for {bad_url}: {error}"
            );
        }
    }

    #[tokio::test]
    async fn it_rejects_disallowed_method() {
        let mut request = sample_request();
        request.method = "TRACE".to_owned();

        let error = parse_params(RawParams { request }).await.err().unwrap();

        assert_eq!(error, "HTTP method is not allowed.");
    }

    #[tokio::test]
    async fn it_rejects_forbidden_headers() {
        let mut request = sample_request();
        request
            .headers
            .insert("Host".to_owned(), "127.0.0.1".to_owned());

        let error = parse_params(RawParams { request }).await.err().unwrap();

        assert_eq!(error, "Header 'Host' is not allowed.");
    }

    #[tokio::test]
    async fn it_rejects_duplicate_case_insensitive_headers() {
        let mut request = sample_request();
        request
            .headers
            .insert("authorization".to_owned(), "Bearer second".to_owned());

        let error = parse_params(RawParams { request }).await.err().unwrap();

        assert!(error.contains("Duplicate HTTP header"));
    }
}

mod when_request_is_valid {
    use super::*;

    #[tokio::test]
    async fn it_accepts_allowlisted_https_request() {
        let result = parse_params(RawParams {
            request: sample_request(),
        })
        .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn it_accepts_explicit_port_443() {
        let mut request = sample_request();
        request.url = "https://api.fly.io:443/graphql".to_owned();

        let result = parse_params(RawParams { request }).await;

        assert!(result.is_ok());
    }
}

mod when_request_targets_planetscale {
    use super::*;

    #[tokio::test]
    async fn it_accepts_planetscale_api_host() {
        let mut request = sample_request();
        request.url =
            "https://api.planetscale.com/v1/organizations/acme/databases/app/branches/main/roles"
                .to_owned();

        let result = parse_params(RawParams { request }).await;

        assert!(result.is_ok());
    }
}
