use super::*;

mod when_sending_an_allowed_request {
    use super::*;

    #[tokio::test]
    async fn it_returns_upstream_status_and_body() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = vec![0u8; 4096];
            let _ = stream.read(&mut buffer).await;
            let body = r#"{"data":{"ok":true}}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(response.as_bytes()).await.unwrap();
        });

        let request = ExternalHttpRequest {
            method: "POST".to_owned(),
            url: "https://api.fly.io/graphql".to_owned(),
            headers: BTreeMap::new(),
            body: "{}".to_owned(),
        };
        let mut overrides = HashMap::new();
        overrides.insert(
            "https://api.fly.io/graphql".to_owned(),
            format!("http://{addr}/graphql"),
        );

        let response = external_http::with_overrides(
            overrides,
            send_external_request_usecase(RawParams { request }),
        )
        .await
        .unwrap();

        assert_eq!(response.status, 200);
        assert_eq!(response.body, r#"{"data":{"ok":true}}"#);
    }
}
