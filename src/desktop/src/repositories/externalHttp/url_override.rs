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

#[cfg(not(test))]
pub(super) fn resolve(url: &str) -> String {
    url.to_owned()
}
