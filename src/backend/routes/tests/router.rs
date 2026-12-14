use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;
use vaultemort::usecases::publish_vault::Operation;

use crate::{routes::build_router, utils::test_support::*};

fn app(volume: &TestVolume) -> axum::Router {
    build_router(
        app_state(volume),
        volume.path.to_string_lossy().into_owned(),
    )
}

async fn send(
    app: &axum::Router,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        builder = builder.header("x-hogvaults-token", token);
    }

    let request = match body {
        Some(json_body) => builder
            .header("content-type", "application/json")
            .body(Body::from(json_body.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };

    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let parsed = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("expected a JSON response")
    };

    (status, parsed)
}

mod when_nobody_is_signed_in {
    use super::*;

    #[tokio::test]
    async fn it_reports_a_healthy_service_and_rejects_vault_reads() {
        let volume = volume();
        let app = app(&volume);

        let (status, _) = send(&app, Method::GET, "/health", None, None).await;
        assert_eq!(status, StatusCode::OK);

        let (status, rejected) = send(&app, Method::GET, "/api/vault", Some("bad"), None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(rejected["code"], "unauthorized");
    }
}

mod when_the_vault_has_no_secrets {
    use super::*;

    #[tokio::test]
    async fn it_returns_the_synced_id_and_version() {
        let mut volume = volume();
        let publication = seed(&volume, Vec::new()).await;
        let peer = serve(&mut volume).await;
        let app = app(&volume);

        let (status, vault) = send(
            &app,
            Method::GET,
            "/api/vault",
            Some(&volume.root_token),
            None,
        )
        .await;

        stop_agent(peer).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(vault["vault_id"], publication.vault_id);
        assert_eq!(vault["admins_version"], publication.admins_version);
        assert_eq!(vault["version"], publication.version);
        assert_eq!(vault["secrets"], json!({}));
    }
}

mod when_an_admin_runs_a_persistent_node {
    use super::*;

    #[tokio::test]
    async fn it_keeps_the_vault_reachable_after_the_original_peer_leaves() {
        let mut volume = volume();
        let peer = seeded_peer(&volume).await;
        volume.network.peers = vec![peer.address.clone()];
        volume.network.check_timeout = std::time::Duration::from_secs(10);
        let app = app(&volume);
        let root_token = volume.root_token.clone();
        let root = Some(root_token.as_str());

        let (status, signed_in) = send(&app, Method::GET, "/api/vault", root, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(signed_in["secrets"]["/app/SEED"], "seed");

        let (status, node) = send(
            &app,
            Method::POST,
            "/api/members/generate",
            root,
            Some(json!({ "persistent": true })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(node["persistent"], true);
        let node_id = node["id"].as_str().unwrap().to_owned();
        wait_for_agent_address(&volume.agents, &root_token).await;

        let (status, before_publish) = send(&app, Method::GET, "/api/vault", root, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(before_publish["labels"], json!({}));

        let (status, published) = send(
            &app,
            Method::POST,
            "/api/publish",
            root,
            Some(json!({
                "expected_admins_version": before_publish["admins_version"],
                "expected_version": before_publish["version"],
                "operations": [
                    { "type": "set_label", "id": node_id, "label": "Seed node" },
                    { "type": "set", "path": "/app/DB_URL", "value": "postgres://prod" }
                ]
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{published}");

        stop_agent(peer).await;
        let (status, reloaded) = send(&app, Method::GET, "/api/vault", root, None).await;
        assert_eq!(status, StatusCode::OK, "{reloaded}");
        assert_eq!(reloaded["version"], published["version"]);
        assert_eq!(reloaded["secrets"]["/app/DB_URL"], "postgres://prod");
        assert_eq!(reloaded["persistent_node_ids"], json!([node_id]));
        assert_eq!(reloaded["labels"][&node_id], "Seed node");

        let (status, blocked) = send(
            &app,
            Method::DELETE,
            &format!("/api/nodes/{node_id}"),
            root,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            blocked["error"],
            "Remove the node label and publish the change before removing this node."
        );
        assert!(volume.agents.lock().await.contains_key(&node_id));
        assert!(volume.path.join(&node_id).is_dir());

        let (status, unlabeled) = send(
            &app,
            Method::POST,
            "/api/publish",
            root,
            Some(json!({
                "expected_admins_version": reloaded["admins_version"],
                "expected_version": reloaded["version"],
                "operations": [{ "type": "remove_label", "id": node_id }]
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{unlabeled}");

        let (status, remaining) = send(
            &app,
            Method::DELETE,
            &format!("/api/nodes/{node_id}"),
            root,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(remaining, json!([]));
        assert!(volume.agents.lock().await.is_empty());
    }
}

mod when_two_topics_share_a_server {
    use super::*;
    use crate::repositories::persistent_node;

    #[tokio::test]
    async fn it_only_lists_and_deletes_nodes_from_the_signed_in_topic() {
        let mut first = volume();
        let second = volume();
        let own = member(&first).await;
        let other = member(&second).await;
        persistent_node::write(&first.path, &own.id, &own.token).unwrap();
        persistent_node::write(&first.path, &other.id, &other.token).unwrap();
        let peer = online_vault(&mut first).await;
        let app = app(&first);
        let token = Some(first.root_token.as_str());

        let (status, vault) = send(&app, Method::GET, "/api/vault", token, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(vault["persistent_node_ids"], json!([own.id]));

        let (status, error) = send(
            &app,
            Method::DELETE,
            &format!("/api/nodes/{}", other.id),
            token,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(error["error"], "Unknown persistent node.");

        let (status, remaining) = send(
            &app,
            Method::DELETE,
            &format!("/api/nodes/{}", own.id),
            token,
            None,
        )
        .await;

        stop_agent(peer).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(remaining, json!([]));
        assert!(!first.path.join(own.id).exists());
        assert_eq!(
            persistent_node::ids_in_vault(&first.path, &second.root_token).unwrap(),
            vec![other.id]
        );
    }
}

mod when_a_member_signs_in {
    use super::*;

    #[tokio::test]
    async fn it_restricts_admin_routes() {
        let mut volume = volume();
        let member = member(&volume).await;
        seed(
            &volume,
            vec![Operation::AddMember("/app/".to_owned(), member.id.clone())],
        )
        .await;
        let peer = serve(&mut volume).await;
        let app = app(&volume);

        let (status, body) = send(&app, Method::GET, "/api/vault", Some(&member.token), None).await;
        stop_agent(peer).await;
        assert_eq!(body["code"], "unauthorized");
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
}

mod when_an_admin_edits_an_existing_vault {
    use super::*;

    #[tokio::test]
    async fn it_moves_a_member_grant_to_a_narrower_path() {
        let mut volume = volume();
        let worker = member(&volume).await;
        let publication = seed(
            &volume,
            vec![Operation::AddMember("/app/".to_owned(), worker.id.clone())],
        )
        .await;
        let peer = serve(&mut volume).await;
        let app = app(&volume);
        let root = Some(volume.root_token.as_str());

        let (status, published) = send(
            &app,
            Method::POST,
            "/api/publish",
            root,
            Some(json!({
                "expected_admins_version": publication.admins_version,
                "expected_version": publication.version,
                "operations": [
                    { "type": "remove_member", "path": "/app/", "id": worker.id },
                    { "type": "add_member", "path": "/app/prod/", "id": worker.id }
                ]
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{published}");

        let (status, vault) = send(&app, Method::GET, "/api/vault", root, None).await;
        stop_agent(peer).await;
        assert_eq!(status, StatusCode::OK, "{vault}");
        assert_eq!(vault["version"], published["version"]);
        assert!(vault["members"].get("/app/").is_none());
        assert_eq!(vault["members"]["/app/prod/"], json!([worker.id]));
    }

    #[tokio::test]
    async fn it_rejects_an_outdated_version() {
        let mut volume = volume();
        let peer = online_vault(&mut volume).await;
        let app = app(&volume);
        let root = Some(volume.root_token.as_str());

        let (status, conflict) = send(
            &app,
            Method::POST,
            "/api/publish",
            root,
            Some(json!({
                "expected_admins_version": 0,
                "expected_version": 0,
                "operations": [
                    { "type": "set", "path": "/app/API_KEY", "value": "key-2" }
                ]
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(conflict["code"], "stale_vault");

        let (status, vault) = send(&app, Method::GET, "/api/vault", root, None).await;
        stop_agent(peer).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(vault["secrets"], json!({ "/app/SEED": "seed" }));
    }

    #[tokio::test]
    async fn it_rejects_a_multiline_secret() {
        let mut volume = volume();
        let publication = create_vault(&volume).await;
        let peer = serve(&mut volume).await;
        let app = app(&volume);

        let (status, body) = send(
            &app,
            Method::POST,
            "/api/publish",
            Some(&volume.root_token),
            Some(json!({
                "expected_admins_version": publication.admins_version,
                "expected_version": publication.version,
                "operations": [
                    { "type": "set", "path": "/app/MULTILINE", "value": "line1\nline2" }
                ]
            })),
        )
        .await;
        stop_agent(peer).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"], "Multiline secret values are not supported.");
    }
}
