use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::{repositories::agent, routes::build_router, utils::test_support::*};

mod when_managing_persistent_nodes {
    use super::*;

    #[tokio::test]
    async fn it_lists_creates_and_deletes_persistent_nodes_with_signed_admin_auth() {
        let mut volume = volume();
        create_vault(&volume).await;
        let peer = serve(&mut volume).await;
        let node = member(&volume).await;
        let app = build_router(
            app_state(&volume),
            volume.path.to_string_lossy().into_owned(),
        );

        let create_req = Request::builder()
            .method(Method::POST)
            .uri("/api/nodes")
            .header("content-type", "application/json")
            .header(
                "x-hogvaults-auth",
                sign_admin_auth(&volume.root_token, "create_node", &node.id),
            )
            .body(Body::from(json!({ "token": node.token }).to_string()))
            .unwrap();
        let create_res = app.clone().oneshot(create_req).await.unwrap();
        assert_eq!(create_res.status(), StatusCode::OK);
        let created: Value =
            serde_json::from_slice(&to_bytes(create_res.into_body(), 1024 * 1024).await.unwrap())
                .unwrap();
        assert_eq!(created["id"], node.id);
        assert_eq!(created["persistent_node_ids"], json!([node.id]));

        let list_req = Request::builder()
            .method(Method::GET)
            .uri("/api/nodes")
            .header(
                "x-hogvaults-auth",
                sign_admin_auth(&volume.root_token, "list_nodes", ""),
            )
            .body(Body::empty())
            .unwrap();
        let list_res = app.clone().oneshot(list_req).await.unwrap();
        assert_eq!(list_res.status(), StatusCode::OK);
        let listed: Value =
            serde_json::from_slice(&to_bytes(list_res.into_body(), 1024 * 1024).await.unwrap())
                .unwrap();
        assert_eq!(listed, json!([node.id]));

        let delete_req = Request::builder()
            .method(Method::DELETE)
            .uri(format!("/api/nodes/{}", node.id))
            .header(
                "x-hogvaults-auth",
                sign_admin_auth(&volume.root_token, "delete_node", &node.id),
            )
            .body(Body::empty())
            .unwrap();
        let delete_res = app.oneshot(delete_req).await.unwrap();
        assert_eq!(delete_res.status(), StatusCode::OK);
        let remaining: Value =
            serde_json::from_slice(&to_bytes(delete_res.into_body(), 1024 * 1024).await.unwrap())
                .unwrap();
        assert_eq!(remaining, json!([]));

        agent::stop_all(&volume.agents).await;
        stop_agent(peer).await;
    }

    #[tokio::test]
    async fn it_rejects_missing_auth_header() {
        let volume = volume();
        let app = build_router(
            app_state(&volume),
            volume.path.to_string_lossy().into_owned(),
        );

        let req = Request::builder()
            .method(Method::GET)
            .uri("/api/nodes")
            .body(Body::empty())
            .unwrap();
        let res = app.oneshot(req).await.unwrap();

        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }
}
