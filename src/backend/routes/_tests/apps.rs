use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    body::to_bytes,
    extract::{Path, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::IntoResponse,
};
use serde_json::{Value, json};
use tokio::sync::Semaphore;

use super::super::apps::{
    AppNameRequest, create_app, create_token, delete_app, list_tokens, rename_app, revoke_token,
    save_secrets,
};
use crate::{
    UiState, repositories::_tests::fake_vault::app_state_with_fake_vault,
    utils::api_error::ApiError,
};

type Calls = Arc<Mutex<Vec<(String, Value)>>>;

async fn fake_vault(respond: fn(&str, &Value) -> (StatusCode, Value)) -> (UiState, Calls) {
    let calls = Calls::default();
    let recorded_calls = calls.clone();
    let vault = Router::new().fallback(move |request: Request| async move {
        assert_eq!(request.headers()["x-vault-token"], "user-token");
        let call = format!("{} {}", request.method(), request.uri());
        let body = to_bytes(request.into_body(), usize::MAX).await.unwrap();
        let body = serde_json::from_slice(&body).unwrap_or_default();
        let (status, response) = respond(&call, &body);
        recorded_calls.lock().unwrap().push((call, body));
        (status, Json(response))
    });
    let state = app_state_with_fake_vault(vault).await;
    let ui_state = UiState {
        vault_address: state.vault_address,
        vault_audit_address: "http://127.0.0.1:1".into(),
        client: state.client,
        requests: Arc::new(Semaphore::new(16)),
    };

    (ui_state, calls)
}

fn user_headers() -> HeaderMap {
    HeaderMap::from_iter([(
        "x-vault-token".parse().unwrap(),
        HeaderValue::from_static("user-token"),
    )])
}

fn called_paths(calls: &Calls) -> Vec<String> {
    calls
        .lock()
        .unwrap()
        .iter()
        .map(|(call, _)| call.clone())
        .collect()
}

fn created_token(call: &str, _: &Value) -> (StatusCode, Value) {
    match call {
        "POST /v1/auth/token/create" => (
            StatusCode::OK,
            json!({ "auth": { "client_token": "app-token", "lease_duration": 3600 } }),
        ),
        _ => (StatusCode::NO_CONTENT, Value::Null),
    }
}

async fn request_token(state: UiState, expiry: &str) -> Result<Json<Value>, StatusCode> {
    let request = json!({ "name": " Production ", "expiry": expiry });

    create_token(
        State(state),
        Path("app1".into()),
        user_headers(),
        Json(serde_json::from_value(request).unwrap()),
    )
    .await
    .map_err(|error| error.into_response().status())
}

#[tokio::test]
async fn creates_fixed_lifetime_app_tokens_with_the_user_token() {
    let (state, calls) = fake_vault(created_token).await;

    let Json(response) = request_token(state, "168").await.unwrap();

    assert_eq!(
        response,
        json!({ "token": "app-token", "lease_duration": 3600 })
    );
    assert_eq!(
        called_paths(&calls),
        [
            "PUT /v1/sys/policies/acl/vaultemort-app-app1",
            "POST /v1/auth/token/create"
        ]
    );
    let calls = calls.lock().unwrap();
    assert!(
        calls[0].1["policy"]
            .as_str()
            .unwrap()
            .contains(r#"path "apps/data/app1""#)
    );
    assert_eq!(
        calls[1].1,
        json!({
            "display_name": "Production",
            "policies": ["vaultemort-app-app1"],
            "no_default_policy": true,
            "no_parent": true,
            "meta": { "vaultemort_app": "app1" },
            "ttl": "168h",
            "explicit_max_ttl": "168h",
            "renewable": false,
        })
    );
}

#[tokio::test]
async fn creates_renewable_periodic_app_tokens() {
    let (state, calls) = fake_vault(created_token).await;

    let _ = request_token(state, "periodic").await.unwrap();

    let options = &calls.lock().unwrap()[1].1;
    assert_eq!(options["period"], "24h");
    assert_eq!(options["renewable"], true);
    assert!(options.get("ttl").is_none());
}

#[tokio::test]
async fn rejects_unsupported_token_lifetimes_before_calling_vault() {
    let (state, calls) = fake_vault(created_token).await;

    let status = request_token(state, "8760").await.unwrap_err();

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(called_paths(&calls).is_empty());
}

fn app_tokens(call: &str, body: &Value) -> (StatusCode, Value) {
    let app_token = json!({ "data": {
        "accessor": body["accessor"],
        "meta": { "vaultemort_app": "app1" },
        "policies": ["vaultemort-app-app1"],
        "creation_time": 1,
    } });
    let accessor = body["accessor"].as_str().unwrap_or_default();

    match (call, accessor) {
        ("PUT /v1/sys/policies/acl/vaultemort-app-app1", _) => {
            (StatusCode::NO_CONTENT, Value::Null)
        }
        ("GET /v1/auth/token/accessors?list=true", _) => (
            StatusCode::OK,
            json!({ "data": { "keys": ["mine", "extra-policy", "other-app", "expired", "racing"] } }),
        ),
        ("POST /v1/auth/token/lookup-accessor", "mine" | "racing") => (StatusCode::OK, app_token),
        ("POST /v1/auth/token/lookup-accessor", "extra-policy") => (
            StatusCode::OK,
            json!({ "data": {
                "meta": { "vaultemort_app": "app1" },
                "policies": ["vaultemort-app-app1", "vaultemort-admin"],
            } }),
        ),
        ("POST /v1/auth/token/lookup-accessor", "other-app") => (
            StatusCode::OK,
            json!({ "data": {
                "meta": { "vaultemort_app": "app2" },
                "policies": ["vaultemort-app-app1"],
            } }),
        ),
        ("POST /v1/auth/token/revoke-accessor", "racing") | (_, "expired") => (
            StatusCode::BAD_REQUEST,
            json!({ "errors": ["invalid accessor"] }),
        ),
        _ => (StatusCode::NO_CONTENT, Value::Null),
    }
}

fn revoked_accessors(calls: &Calls) -> Vec<Value> {
    calls
        .lock()
        .unwrap()
        .iter()
        .filter(|(call, _)| call == "POST /v1/auth/token/revoke-accessor")
        .map(|(_, body)| body["accessor"].clone())
        .collect()
}

#[tokio::test]
async fn deletes_apps_after_denying_access_and_revoking_their_tokens() {
    let (state, calls) = fake_vault(app_tokens).await;

    let status = delete_app(State(state), Path("app1".into()), user_headers()).await;

    assert_eq!(status.ok(), Some(StatusCode::NO_CONTENT));
    let paths = called_paths(&calls);
    assert_eq!(paths[0], "PUT /v1/sys/policies/acl/vaultemort-app-app1");
    assert_eq!(paths.last().unwrap(), "DELETE /v1/apps/metadata/app1");
    assert!(
        calls.lock().unwrap()[0].1["policy"]
            .as_str()
            .unwrap()
            .contains("deny")
    );
    assert_eq!(revoked_accessors(&calls), ["mine", "racing"]);
}

#[tokio::test]
async fn keeps_apps_when_access_cannot_be_denied() {
    let (state, calls) = fake_vault(|_, _| {
        (
            StatusCode::FORBIDDEN,
            json!({ "errors": ["permission denied"] }),
        )
    })
    .await;

    let error = delete_app(State(state), Path("app1".into()), user_headers())
        .await
        .unwrap_err();

    assert_eq!(error.status, StatusCode::FORBIDDEN);
    assert_eq!(error.errors, ["permission denied"]);
    assert_eq!(called_paths(&calls).len(), 1);
}

async fn revoke(accessor: &str) -> (Result<StatusCode, StatusCode>, Calls) {
    let (state, calls) = fake_vault(app_tokens).await;
    let path = Path(("app1".to_owned(), accessor.to_owned()));

    let result = revoke_token(State(state), path, user_headers())
        .await
        .map_err(|error| error.status);

    (result, calls)
}

#[tokio::test]
async fn revokes_tokens_owned_by_the_app() {
    let (result, calls) = revoke("mine").await;

    assert_eq!(result, Ok(StatusCode::NO_CONTENT));
    assert_eq!(revoked_accessors(&calls), ["mine"]);
}

#[tokio::test]
async fn refuses_to_revoke_tokens_of_other_apps_or_with_extra_policies() {
    for accessor in ["other-app", "extra-policy"] {
        let (result, calls) = revoke(accessor).await;

        assert_eq!(result, Err(StatusCode::FORBIDDEN));
        assert!(revoked_accessors(&calls).is_empty());
    }
}

#[tokio::test]
async fn lists_only_live_tokens_owned_by_the_app() {
    let (state, calls) = fake_vault(app_tokens).await;

    let Json(response) = list_tokens(State(state), Path("app1".into()), user_headers())
        .await
        .ok()
        .unwrap();

    let accessors: Vec<_> = response["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|token| token["accessor"].clone())
        .collect();
    assert_eq!(accessors, ["mine", "racing"]);
    assert!(revoked_accessors(&calls).is_empty());
}

fn existing_apps(call: &str, _: &Value) -> (StatusCode, Value) {
    match call {
        "GET /v1/apps/metadata?list=true" => (
            StatusCode::OK,
            json!({ "data": { "keys": ["website-id", "legacy", "folder/"] } }),
        ),
        "GET /v1/apps/metadata/website-id" => (
            StatusCode::OK,
            json!({ "data": { "custom_metadata": { "vaultemort_name": "website", "owner": "ops" } } }),
        ),
        "GET /v1/apps/metadata/legacy" => (
            StatusCode::OK,
            json!({ "data": { "custom_metadata": null } }),
        ),
        _ => (StatusCode::NO_CONTENT, Value::Null),
    }
}

fn name_request(name: &str) -> Json<AppNameRequest> {
    Json(serde_json::from_value(json!({ "name": name })).unwrap())
}

#[tokio::test]
async fn creates_apps_with_generated_ids_and_empty_secrets() {
    let (state, calls) = fake_vault(existing_apps).await;

    let Json(response) = create_app(State(state), user_headers(), name_request(" shop "))
        .await
        .ok()
        .unwrap();

    let id = response["id"].as_str().unwrap();
    assert!(uuid::Uuid::parse_str(id).is_ok());
    let calls = calls.lock().unwrap();
    let writes = &calls[calls.len() - 2..];
    assert_eq!(writes[0].0, format!("POST /v1/apps/data/{id}"));
    assert_eq!(writes[0].1, json!({ "data": {}, "options": { "cas": 0 } }));
    assert_eq!(writes[1].0, format!("POST /v1/apps/metadata/{id}"));
    assert_eq!(
        writes[1].1,
        json!({ "custom_metadata": { "vaultemort_name": "shop" } })
    );
}

#[tokio::test]
async fn creates_the_first_app_when_vault_has_no_apps() {
    let (state, calls) = fake_vault(|call, _| match call {
        "GET /v1/apps/metadata?list=true" => (StatusCode::NOT_FOUND, json!({ "errors": [] })),
        _ => (StatusCode::NO_CONTENT, Value::Null),
    })
    .await;

    let result = create_app(State(state), user_headers(), name_request("shop")).await;

    assert!(result.is_ok());
    assert_eq!(called_paths(&calls).len(), 3);
}

#[tokio::test]
async fn rejects_invalid_app_names_before_calling_vault() {
    for name in ["", "Website", "-website", "web/site", &"a".repeat(64)] {
        let (state, calls) = fake_vault(existing_apps).await;

        let error = create_app(State(state), user_headers(), name_request(name))
            .await
            .err()
            .unwrap();

        assert_eq!(error.status, StatusCode::BAD_REQUEST);
        assert!(called_paths(&calls).is_empty());
    }
}

#[tokio::test]
async fn rejects_duplicate_app_names_without_writing() {
    for name in ["website", "legacy"] {
        let (state, calls) = fake_vault(existing_apps).await;

        let error = create_app(State(state), user_headers(), name_request(name))
            .await
            .err()
            .unwrap();

        assert_eq!(error.status, StatusCode::CONFLICT);
        assert!(
            called_paths(&calls)
                .iter()
                .all(|call| call.starts_with("GET "))
        );
    }
}

async fn rename(app: &str, name: &str) -> (Result<StatusCode, StatusCode>, Calls) {
    let (state, calls) = fake_vault(existing_apps).await;

    let result = rename_app(
        State(state),
        Path(app.into()),
        user_headers(),
        name_request(name),
    )
    .await
    .map_err(|error| error.status);

    (result, calls)
}

#[tokio::test]
async fn renames_apps_while_keeping_custom_metadata() {
    let (result, calls) = rename("website-id", "shop").await;

    assert_eq!(result, Ok(StatusCode::NO_CONTENT));
    let calls = calls.lock().unwrap();
    let (call, body) = calls.last().unwrap();
    assert_eq!(call, "POST /v1/apps/metadata/website-id");
    assert_eq!(
        body,
        &json!({ "custom_metadata": { "vaultemort_name": "shop", "owner": "ops" } })
    );
}

#[tokio::test]
async fn allows_renaming_an_app_to_its_current_name() {
    let (result, _) = rename("website-id", "website").await;

    assert_eq!(result, Ok(StatusCode::NO_CONTENT));
}

#[tokio::test]
async fn rejects_renaming_to_another_apps_name() {
    let (result, calls) = rename("legacy", "website").await;

    assert_eq!(result, Err(StatusCode::CONFLICT));
    assert!(
        called_paths(&calls)
            .iter()
            .all(|call| call.starts_with("GET "))
    );
}

async fn save(secrets: Value) -> (Result<Json<Value>, ApiError>, Calls) {
    let (state, calls) =
        fake_vault(|_, _| (StatusCode::OK, json!({ "data": { "version": 4 } }))).await;
    let request = Json(serde_json::from_value(json!({ "secrets": secrets })).unwrap());

    let result = save_secrets(State(state), Path("app1".into()), user_headers(), request).await;

    (result, calls)
}

#[tokio::test]
async fn saves_secrets_as_a_plain_vault_payload() {
    let (result, calls) = save(json!([
        { "name": "API_KEY", "value": "secret" },
        { "name": "EMPTY", "value": "" },
    ]))
    .await;

    assert_eq!(result.ok().unwrap().0, json!({ "version": 4 }));
    assert_eq!(
        calls.lock().unwrap()[..],
        [(
            "POST /v1/apps/data/app1".to_owned(),
            json!({ "data": { "API_KEY": "secret", "EMPTY": "" } })
        )]
    );
}

#[tokio::test]
async fn rejects_unnamed_and_duplicate_secrets_before_calling_vault() {
    let invalid_secrets = [
        (
            json!([{ "name": " ", "value": "x" }]),
            "Every secret needs a name.",
        ),
        (
            json!([{ "name": "KEY", "value": "a" }, { "name": "KEY", "value": "b" }]),
            "Duplicate secret name: KEY",
        ),
    ];

    for (secrets, message) in invalid_secrets {
        let (result, calls) = save(secrets).await;

        let error = result.err().unwrap();
        assert_eq!(error.status, StatusCode::BAD_REQUEST);
        assert_eq!(error.errors, [message]);
        assert!(called_paths(&calls).is_empty());
    }
}
