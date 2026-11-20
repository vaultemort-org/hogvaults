use std::{sync::Arc, time::Duration};

use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};

use tokio::sync::Semaphore;

pub(crate) async fn limit_requests(
    State(requests): State<Arc<Semaphore>>,
    request: Request,
    next: Next,
) -> Response {
    let Ok(_permit) = requests.try_acquire() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };

    match tokio::time::timeout(Duration::from_secs(65), next.run(request)).await {
        Ok(response) => response,
        Err(_) => StatusCode::REQUEST_TIMEOUT.into_response(),
    }
}
