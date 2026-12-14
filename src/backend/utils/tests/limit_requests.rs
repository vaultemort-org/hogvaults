use std::time::{Duration, Instant};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    middleware,
    routing::get,
};
use tower::ServiceExt;

use crate::{
    new_app_state,
    utils::{
        app_state::AppState, middleware::limit_requests::limit_requests,
        test_support::offline_network,
    },
};

const MAX_REQUESTS_PER_WINDOW: usize = 300;

fn app() -> Router {
    app_with_state(new_app_state("/unused".into(), offline_network()))
}

fn app_with_state(state: AppState) -> Router {
    Router::new()
        .route("/", get(|| async { "ok" }))
        .layer(middleware::from_fn_with_state(state, limit_requests))
}

async fn request_from(app: &Router, client_ip: Option<&str>) -> StatusCode {
    let mut request = Request::builder().uri("/");
    if let Some(ip) = client_ip {
        request = request.header("fly-client-ip", ip);
    }

    app.clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
        .status()
}

mod when_a_client_stays_within_the_window_limit {
    use super::*;

    #[tokio::test]
    async fn it_lets_every_request_through() {
        let app = app();

        for _ in 0..MAX_REQUESTS_PER_WINDOW {
            assert_eq!(request_from(&app, Some("10.0.0.1")).await, StatusCode::OK);
        }
    }
}

mod when_a_client_exceeds_the_window_limit {
    use super::*;

    #[tokio::test]
    async fn it_rejects_further_requests_with_429() {
        let app = app();
        for _ in 0..MAX_REQUESTS_PER_WINDOW {
            request_from(&app, Some("10.0.0.1")).await;
        }

        assert_eq!(
            request_from(&app, Some("10.0.0.1")).await,
            StatusCode::TOO_MANY_REQUESTS
        );
    }

    #[tokio::test]
    async fn it_keeps_serving_other_clients() {
        let app = app();
        for _ in 0..=MAX_REQUESTS_PER_WINDOW {
            request_from(&app, Some("10.0.0.1")).await;
        }

        assert_eq!(request_from(&app, Some("10.0.0.2")).await, StatusCode::OK);
    }
}

mod when_the_request_has_no_fly_client_ip {
    use super::*;

    #[tokio::test]
    async fn it_counts_it_as_the_local_client() {
        let app = app();
        for _ in 0..MAX_REQUESTS_PER_WINDOW {
            request_from(&app, None).await;
        }

        assert_eq!(
            request_from(&app, None).await,
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(request_from(&app, Some("10.0.0.3")).await, StatusCode::OK);
    }
}

mod when_earlier_requests_are_older_than_the_window {
    use super::*;

    #[tokio::test]
    async fn it_forgets_them() {
        let state = new_app_state("/unused".into(), offline_network());
        let expired = Instant::now() - Duration::from_secs(61);
        state.request_times.lock().unwrap().insert(
            "10.0.0.1".to_owned(),
            vec![expired; MAX_REQUESTS_PER_WINDOW],
        );
        let app = app_with_state(state.clone());

        assert_eq!(request_from(&app, Some("10.0.0.1")).await, StatusCode::OK);
        assert_eq!(state.request_times.lock().unwrap()["10.0.0.1"].len(), 1);
    }
}
