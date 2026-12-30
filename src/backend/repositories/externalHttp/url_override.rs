#[cfg(all(debug_assertions, not(test)))]
use std::env;

#[cfg(test)]
use std::{collections::HashMap, future::Future};

#[cfg(test)]
tokio::task_local! {
    static TEST_URL_OVERRIDES: HashMap<String, String>;
}

#[cfg(test)]
pub(crate) async fn with_overrides<F, T>(overrides: HashMap<String, String>, future: F) -> T
where
    F: Future<Output = T>,
{
    TEST_URL_OVERRIDES.scope(overrides, future).await
}

#[cfg(test)]
pub(super) fn resolve(url: &str) -> String {
    let overridden = TEST_URL_OVERRIDES
        .try_with(|map| map.get(url).cloned())
        .ok()
        .flatten();

    overridden.unwrap_or_else(|| url.to_owned())
}

// -------------------------------------------------------------------------
// TEST-ONLY OVERRIDES (debug builds only — compiled out of release binaries).
// Redirects provider API URLs to local mock servers for E2E tests.
// -------------------------------------------------------------------------
#[cfg(all(debug_assertions, not(test)))]
pub(super) fn resolve(url: &str) -> String {
    if url == "https://api.fly.io/graphql"
        && let Ok(override_url) = env::var("TEST_PROXY_FLY_GRAPHQL_URL")
    {
        return override_url;
    }

    if let Some(suffix) = url.strip_prefix("https://api.planetscale.com/v1")
        && let Ok(base_override) = env::var("TEST_PROXY_PLANETSCALE_API_URL")
    {
        let base = base_override.trim_end_matches('/');
        return format!("{base}{suffix}");
    }

    url.to_owned()
}
// -------------------------------------------------------------------------

#[cfg(not(any(test, debug_assertions)))]
pub(super) fn resolve(url: &str) -> String {
    url.to_owned()
}
