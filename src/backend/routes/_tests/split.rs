use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use axum::{Router, extract::Request, http::StatusCode};
use tokio::sync::Semaphore;

use crate::{
    UiState,
    repositories::_tests::fake_vault::{app_state_with_fake_vault, temporary_file_path},
    router,
};

#[tokio::test]
async fn ui_calls_only_fixed_vault_actions() {
    let upstream_calls = Arc::new(AtomicUsize::new(0));
    let calls = upstream_calls.clone();
    let upstream =
        app_state_with_fake_vault(Router::new().fallback(move |request: Request| async move {
            calls.fetch_add(1, Ordering::Relaxed);
            assert_eq!(request.uri(), "/v1/apps/metadata/example");
            assert_eq!(request.headers()["x-vault-token"], "example-token");
            assert!(!request.headers().contains_key("cookie"));
            "from Vault"
        }))
        .await;
    let assets = temporary_file_path();
    std::fs::create_dir(&assets).unwrap();
    std::fs::write(assets.join("index.html"), "frontend").unwrap();
    let ui = app_state_with_fake_vault(router::frontend(
        UiState {
            vault_address: upstream.vault_address,
            vault_audit_address: "http://127.0.0.1:1".into(),
            client: upstream.client,
            requests: Arc::new(Semaphore::new(16)),
        },
        assets.to_str().unwrap().into(),
    ))
    .await;
    let request = |path| ui.client.get(format!("{}{path}", ui.vault_address));

    assert_eq!(
        request("/").send().await.unwrap().text().await.unwrap(),
        "frontend"
    );
    assert_eq!(
        request("/v1/sys/seal-status")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        request("/api/vault/metadata/example")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        request("/api/vault/metadata/example?list=false")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        request("/api/vault/secrets/name%2Fother")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        request("/api/vault/metadata/example")
            .header("X-Vault-Namespace", "test")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );

    for body in [
        "invalid json",
        "null",
        "[]",
        "\"text\"",
        r#"{"secrets":{"key":1}}"#,
    ] {
        let response = ui
            .client
            .post(format!("{}/api/vault/secrets/example", ui.vault_address))
            .header("X-Vault-Token", "example-token")
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await
            .unwrap();

        assert!(response.status().is_client_error());
    }

    assert_eq!(upstream_calls.load(Ordering::Relaxed), 0);

    let response = request("/api/vault/metadata/example")
        .header("X-Vault-Token", "example-token")
        .header("Cookie", "session=ignored")
        .send()
        .await
        .unwrap();
    assert_eq!(response.text().await.unwrap(), "from Vault");
    assert_eq!(upstream_calls.load(Ordering::Relaxed), 1);
    std::fs::remove_dir_all(assets).unwrap();
}

#[tokio::test]
async fn ui_sends_token_usage_only_to_audit_upstream() {
    let calls = Arc::new(AtomicUsize::new(0));
    let audit_calls = calls.clone();
    let audit = app_state_with_fake_vault(Router::new().fallback(move |request: Request| {
        let calls = audit_calls.clone();
        async move {
            calls.fetch_add(1, Ordering::Relaxed);
            assert_eq!(request.method(), "POST");
            assert_eq!(request.uri(), "/api/token-usage");
            assert_eq!(request.headers()["x-vault-token"], "example-token");
            assert!(!request.headers().contains_key("cookie"));
            let body = axum::body::to_bytes(request.into_body(), 1024)
                .await
                .unwrap();
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
                serde_json::json!({ "accessors": ["accessor"] })
            );
            axum::Json(serde_json::json!({ "usage": [] }))
        }
    }))
    .await;
    let assets = temporary_file_path();
    std::fs::create_dir(&assets).unwrap();
    let ui = app_state_with_fake_vault(router::frontend(
        UiState {
            vault_address: "http://127.0.0.1:1".into(),
            vault_audit_address: audit.vault_address,
            client: audit.client,
            requests: Arc::new(Semaphore::new(16)),
        },
        assets.to_str().unwrap().into(),
    ))
    .await;
    let request = || {
        ui.client
            .post(format!("{}/api/token-usage", ui.vault_address))
            .json(&serde_json::json!({ "accessors": ["accessor"] }))
    };
    assert_eq!(
        request().send().await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    let response = request()
        .header("X-Vault-Token", "example-token")
        .header("Cookie", "session=ignored")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.json::<serde_json::Value>().await.unwrap(),
        serde_json::json!({ "usage": [] })
    );
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    std::fs::remove_dir_all(assets).unwrap();
}

#[tokio::test]
async fn audit_api_exposes_only_token_usage() {
    let vault = app_state_with_fake_vault(Router::new()).await;
    let audit = app_state_with_fake_vault(crate::audit_app::router(vault)).await;
    for path in ["/health", "/ready", "/v1/sys/seal-status"] {
        assert_eq!(
            audit
                .client
                .get(format!("{}{path}", audit.vault_address))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
    }
    assert_eq!(
        audit
            .client
            .get(format!("{}/api/token-usage", audit.vault_address))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::METHOD_NOT_ALLOWED
    );
    assert_eq!(
        audit
            .client
            .post(format!("{}/api/token-usage", audit.vault_address))
            .json(&serde_json::json!({ "accessors": ["accessor"] }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
}
