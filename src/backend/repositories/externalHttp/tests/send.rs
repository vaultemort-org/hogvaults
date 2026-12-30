use super::*;

const ONE_MIB: usize = 1024 * 1024;

fn fly_override(target: String) -> HashMap<String, String> {
    let mut overrides = HashMap::new();
    overrides.insert("https://api.fly.io/graphql".to_owned(), target);
    overrides
}

mod when_upstream_responds {
    use super::*;

    #[tokio::test]
    async fn it_forwards_method_headers_and_body_and_returns_status_and_body() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = vec![0u8; 4096];
            let read = stream.read(&mut buffer).await.unwrap();
            let raw = String::from_utf8_lossy(&buffer[..read]).to_string();

            let body = r#"{"ok":true}"#;
            let response = format!(
                "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(response.as_bytes()).await.unwrap();
            raw
        });

        let mut headers = BTreeMap::new();
        headers.insert("Authorization".to_owned(), "Bearer secret".to_owned());
        headers.insert("Content-Type".to_owned(), "application/json".to_owned());
        let request = ExternalHttpRequest {
            method: "POST".to_owned(),
            url: "https://api.fly.io/graphql".to_owned(),
            headers,
            body: r#"{"query":"{}"}"#.to_owned(),
        };
        let overrides = fly_override(format!("http://{addr}/graphql"));

        let response = with_overrides(overrides, send(&request)).await.unwrap();

        let captured = server.await.unwrap();
        assert!(captured.starts_with("POST /graphql HTTP/1.1"));
        assert!(
            captured
                .to_ascii_lowercase()
                .contains("authorization: bearer secret")
        );
        assert!(captured.ends_with(r#"{"query":"{}"}"#));
        assert_eq!(response.status, 201);
        assert_eq!(response.body, r#"{"ok":true}"#);
    }

    #[tokio::test]
    async fn it_does_not_follow_redirects() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = vec![0u8; 4096];
            let _ = stream.read(&mut buffer).await;
            let response = "HTTP/1.1 302 Found\r\nLocation: http://169.254.169.254/latest\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            stream.write_all(response.as_bytes()).await.unwrap();
        });

        let request = ExternalHttpRequest {
            method: "GET".to_owned(),
            url: "https://api.fly.io/graphql".to_owned(),
            headers: BTreeMap::new(),
            body: String::new(),
        };
        let overrides = fly_override(format!("http://{addr}/graphql"));

        let response = with_overrides(overrides, send(&request)).await.unwrap();

        assert_eq!(response.status, 302);
    }
}

mod when_upstream_is_unreachable {
    use super::*;

    #[tokio::test]
    async fn it_returns_provider_error() {
        let request = ExternalHttpRequest {
            method: "POST".to_owned(),
            url: "https://api.fly.io/graphql".to_owned(),
            headers: BTreeMap::new(),
            body: String::new(),
        };
        let overrides = fly_override("http://127.0.0.1:1/graphql".to_owned());

        let error = with_overrides(overrides, send(&request)).await.unwrap_err();

        assert!(matches!(error, ApiError::Provider(_)));
    }
}

mod when_upstream_response_is_invalid {
    use super::*;

    #[tokio::test]
    async fn it_rejects_responses_over_one_mib() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = vec![0u8; 4096];
            let _ = stream.read(&mut buffer).await;
            let body = vec![b'a'; ONE_MIB + 1];
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes()).await;
            let _ = stream.write_all(&body).await;
        });

        let request = ExternalHttpRequest {
            method: "GET".to_owned(),
            url: "https://api.fly.io/graphql".to_owned(),
            headers: BTreeMap::new(),
            body: String::new(),
        };
        let overrides = fly_override(format!("http://{addr}/graphql"));

        let error = with_overrides(overrides, send(&request)).await.unwrap_err();

        assert_eq!(
            error,
            ApiError::Provider("External API response exceeded size limit.".to_owned())
        );
    }

    #[tokio::test]
    async fn it_rejects_non_utf8_response_bodies() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = vec![0u8; 4096];
            let _ = stream.read(&mut buffer).await;
            let body: &[u8] = &[0xff, 0xfe, 0xfd];
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(header.as_bytes()).await.unwrap();
            stream.write_all(body).await.unwrap();
        });

        let request = ExternalHttpRequest {
            method: "GET".to_owned(),
            url: "https://api.fly.io/graphql".to_owned(),
            headers: BTreeMap::new(),
            body: String::new(),
        };
        let overrides = fly_override(format!("http://{addr}/graphql"));

        let error = with_overrides(overrides, send(&request)).await.unwrap_err();

        assert!(matches!(error, ApiError::Provider(_)));
    }
}
