use std::time::{Duration, Instant};

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::utils::{api_error::ApiError, app_state::AppState};

const WINDOW: Duration = Duration::from_secs(60);
const MAX_REQUESTS_PER_WINDOW: usize = 300;

pub async fn limit_requests(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let client_ip = request
        .headers()
        .get("fly-client-ip")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("local")
        .to_owned();

    let now = Instant::now();
    {
        let mut request_times = state.request_times.lock().unwrap();
        request_times.retain(|_, times| {
            times.retain(|time| now.duration_since(*time) < WINDOW);
            !times.is_empty()
        });

        let client_times = request_times.entry(client_ip).or_default();
        if client_times.len() >= MAX_REQUESTS_PER_WINDOW {
            return ApiError::RateLimited.into_response();
        }

        client_times.push(now);
    }

    next.run(request).await
}
