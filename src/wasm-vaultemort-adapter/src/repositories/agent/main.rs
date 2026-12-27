use super::*;

pub async fn start(token: String, peers: Vec<EndpointAddr>) -> Result<Storage, WasmError> {
    let mut slot = ACTIVE_NODE.lock().await;

    if let Some(previous) = slot.take() {
        stop_running(previous).await;
    }

    let storage = Storage::memory();
    let config = NodeConfig {
        token,
        peers,
        storage: storage.clone(),
    };
    let node = start_and_verify(config).await?;
    *slot = Some(node);

    Ok(storage)
}

pub async fn stop() {
    let mut slot = ACTIVE_NODE.lock().await;

    if let Some(node) = slot.take() {
        stop_running(node).await;
    }
}

pub async fn reconnect() -> Result<bool, WasmError> {
    let mut slot = ACTIVE_NODE.lock().await;
    let Some(current) = slot.take() else {
        return Ok(false);
    };

    let config = stop_and_take_config(current).await;
    let restarted = start_and_verify(config).await?;
    *slot = Some(restarted);

    Ok(true)
}

pub async fn read_active(token: &str) -> Option<Storage> {
    let slot = ACTIVE_NODE.lock().await;

    let node = slot.as_ref()?;
    if *node.done.borrow() || node.config.token != token {
        return None;
    }

    Some(node.config.storage.clone())
}

// Holds ACTIVE_NODE across the action; callers must not re-enter agent functions inside action.
pub async fn with_paused<F, Fut, T>(action: F) -> Result<T, WasmError>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<(T, Storage), WasmError>>,
{
    let mut slot = ACTIVE_NODE.lock().await;
    let paused = slot.take();

    let previous = match paused {
        Some(node) => Some(stop_and_take_config(node).await),
        None => None,
    };

    let outcome = action().await;

    if let Some(mut config) = previous {
        if let Ok((_, ref updated)) = outcome {
            config.storage = updated.clone();
        }

        if let Ok(restarted) = start_and_verify(config).await {
            *slot = Some(restarted);
        }
    }

    let (value, _) = outcome?;
    Ok(value)
}

// support
async fn start_and_verify(config: NodeConfig) -> Result<RunningNode, WasmError> {
    let (node, mut startup) = spawn_agent(config);

    let Ok(state) = startup
        .wait_for(|state| !matches!(state, AgentStartup::Pending))
        .await
    else {
        stop_running(node).await;
        return Err(WasmError::internal(SYNC_TIMEOUT_MESSAGE.to_owned()));
    };

    let state = state.clone();
    match state {
        AgentStartup::Verified => Ok(node),
        AgentStartup::Failed(message) => {
            stop_running(node).await;
            Err(WasmError::internal(message))
        }
        AgentStartup::Pending => unreachable!("wait_for excludes Pending"),
    }
}

fn spawn_agent(config: NodeConfig) -> (RunningNode, watch::Receiver<AgentStartup>) {
    let shutdown = CancellationToken::new();
    let (done_tx, done_rx) = watch::channel(false);
    let (startup_tx, startup_rx) = watch::channel(AgentStartup::Pending);

    let agent_token = config.token.clone();
    let agent_peers = config.peers.clone();
    let agent_storage = config.storage.clone();
    let agent_shutdown = shutdown.clone();

    spawn_task(async move {
        let report_startup = startup_tx.clone();
        let network = NetworkConfig {
            peers: agent_peers,
            check_timeout: SYNC_TIMEOUT,
            mdns: true,
            ..NetworkConfig::default()
        };

        let result = start_agent_usecase(start_agent::RawParams {
            token: Some(agent_token),
            storage: agent_storage,
            sync: SyncOptions {
                network,
                shutdown: agent_shutdown,
                report: Arc::new(move |event| {
                    if matches!(event, AgentEvent::Verified) {
                        report_startup.send_replace(AgentStartup::Verified);
                    }
                }),
            },
            mode: SyncMode::Live,
            interval: None,
            path: None,
            command: Vec::new(),
        })
        .await;

        if matches!(*startup_tx.borrow(), AgentStartup::Pending) {
            let message = match result {
                Err(UsecaseError::InvalidParams(error)) => error.to_string(),
                _ => SYNC_TIMEOUT_MESSAGE.to_owned(),
            };
            startup_tx.send_replace(AgentStartup::Failed(message));
        }

        done_tx.send_replace(true);
    });

    let node = RunningNode {
        config,
        shutdown,
        done: done_rx,
    };

    (node, startup_rx)
}

async fn stop_and_take_config(node: RunningNode) -> NodeConfig {
    let RunningNode {
        config,
        shutdown,
        mut done,
    } = node;

    shutdown.cancel();
    let _ = done.wait_for(|finished| *finished).await;

    config
}

async fn stop_running(node: RunningNode) {
    let _ = stop_and_take_config(node).await;
}

#[cfg(target_arch = "wasm32")]
fn spawn_task<F>(future: F)
where
    F: Future<Output = ()> + 'static,
{
    wasm_bindgen_futures::spawn_local(future);
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_task<F>(future: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(future);
}
