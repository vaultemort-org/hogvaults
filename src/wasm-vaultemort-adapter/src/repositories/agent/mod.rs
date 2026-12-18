mod main;

use std::{
    future::Future,
    sync::{Arc, LazyLock},
    time::Duration,
};

use iroh::EndpointAddr;
use tokio::sync::{Mutex, watch};
use tokio_util::sync::CancellationToken;
use vaultemort::{
    NetworkConfig, Storage, SyncOptions, UsecaseError,
    usecases::start_agent::{self, AgentEvent, SyncMode, start_agent_usecase},
};

use crate::utils::wasm_error::WasmError;

const SYNC_TIMEOUT: Duration = Duration::from_secs(20);
const SYNC_TIMEOUT_MESSAGE: &str =
    "No vault peer confirmed the sync. Make sure a vault node is online.";

pub use main::{read_active, reconnect, start, stop, with_paused};

struct NodeConfig {
    token: String,
    peers: Vec<EndpointAddr>,
    storage: Storage,
}

struct RunningNode {
    config: NodeConfig,
    shutdown: CancellationToken,
    done: watch::Receiver<bool>,
}

#[derive(Clone)]
enum AgentStartup {
    Pending,
    Verified,
    Failed(String),
}

static ACTIVE_NODE: LazyLock<Mutex<Option<RunningNode>>> = LazyLock::new(|| Mutex::new(None));

#[cfg(test)]
static TEST_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

#[cfg(test)]
pub(crate) async fn test_lock() -> tokio::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{repositories::vault, utils::test_support::*};
    use std::sync::atomic::{AtomicBool, Ordering};

    mod read_active;
    mod reconnect;
    mod start;
    mod stop;
    mod with_paused;
}
