use super::*;

mod when_admin_proxies_an_allowed_request {
    use super::*;

    #[tokio::test]
    async fn it_forwards_request_and_returns_upstream_status_and_body() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let overrides = spawn_mock_fly_server(vec![(
            200,
            r#"{"data":{"app":{"id":"app-1","organization":{"id":"org-1"}}}}"#,
        )])
        .await;

        let mut headers = BTreeMap::new();
        headers.insert("Authorization".to_owned(), "FlyV1 fm2_pat".to_owned());
        headers.insert("Content-Type".to_owned(), "application/json".to_owned());
        let request = ExternalHttpRequest {
            method: "POST".to_owned(),
            url: "https://api.fly.io/graphql".to_owned(),
            headers,
            body: r#"{"query":"{}"}"#.to_owned(),
        };
        let auth = sign_proxy_auth(&volume.root_token, &request);

        let response = external_http::with_overrides(
            overrides,
            proxy_external_request_usecase(RawParams {
                auth: Some(auth),
                network: volume.network,
                agents: volume.agents,
                request,
            }),
        )
        .await
        .unwrap();

        assert_eq!(response.status, 200);
        assert_eq!(
            response.body,
            r#"{"data":{"app":{"id":"app-1","organization":{"id":"org-1"}}}}"#
        );

        stop_agent(peer).await;
    }
}

mod when_upstream_returns_non_2xx {
    use super::*;

    #[tokio::test]
    async fn it_returns_the_upstream_status_and_body_verbatim() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let overrides = spawn_mock_fly_server(vec![(401, "unauthorized")]).await;

        let request = ExternalHttpRequest {
            method: "POST".to_owned(),
            url: "https://api.fly.io/graphql".to_owned(),
            headers: BTreeMap::new(),
            body: "{}".to_owned(),
        };
        let auth = sign_proxy_auth(&volume.root_token, &request);

        let response = external_http::with_overrides(
            overrides,
            proxy_external_request_usecase(RawParams {
                auth: Some(auth),
                network: volume.network,
                agents: volume.agents,
                request,
            }),
        )
        .await
        .unwrap();

        assert_eq!(response.status, 401);
        assert_eq!(response.body, "unauthorized");

        stop_agent(peer).await;
    }
}
