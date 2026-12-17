use super::*;

pub async fn start(
    agents: &Agents,
    id: &str,
    token: String,
    storage: Storage,
    network: NetworkConfig,
) {
    stop(agents, id).await;

    let topic = validation::token_topic(&token).to_owned();
    let address = Arc::new(Mutex::new(None));
    let shutdown = CancellationToken::new();
    let task = tokio::spawn(run_agent(
        token,
        storage,
        network,
        shutdown.clone(),
        address.clone(),
    ));
    let running = RunningAgent {
        topic,
        address,
        shutdown,
        task,
    };

    agents.lock().await.insert(id.to_owned(), running);
}

pub async fn stop(agents: &Agents, id: &str) {
    let Some(running) = agents.lock().await.remove(id) else {
        return;
    };

    running.shutdown.cancel();
    let _ = running.task.await;
}

pub async fn stop_all(agents: &Agents) {
    let ids: Vec<String> = agents.lock().await.keys().cloned().collect();
    for id in ids {
        stop(agents, &id).await;
    }
}

pub async fn add_local_persistent_nodes_to_network(
    mut network: NetworkConfig,
    agents: &Agents,
    topic: &str,
) -> NetworkConfig {
    let agents = agents.lock().await;
    for running in agents.values() {
        if running.topic != topic {
            continue;
        }

        if let Some(address) = running.address.lock().unwrap().clone() {
            network.peers.push(address);
        }
    }

    network
}

// support
async fn run_agent(
    token: String,
    storage: Storage,
    network: NetworkConfig,
    shutdown: CancellationToken,
    address: Arc<Mutex<Option<EndpointAddr>>>,
) {
    let mut retry_delay = Duration::from_secs(1);
    while !shutdown.is_cancelled() {
        let agent_address = address.clone();
        let result = start_agent_usecase(start_agent::RawParams {
            token: Some(token.clone()),
            storage: storage.clone(),
            sync: SyncOptions {
                network: network.clone(),
                shutdown: shutdown.clone(),
                report: Arc::new(move |event| {
                    if let AgentEvent::Listening { address, .. } = event {
                        *agent_address.lock().unwrap() = Some(address);
                    }
                }),
            },
            mode: SyncMode::Live,
            interval: None,
            path: None,
            command: Vec::new(),
        })
        .await;

        match result {
            Ok(_) => return,
            Err(
                UsecaseError::Failure(_) | UsecaseError::InvalidParams(ParamError::AgentRunning),
            ) => {}
            Err(error) => {
                eprintln!("persistent node stopped: {error}");
                return;
            }
        }

        tokio::select! {
            _ = shutdown.cancelled() => return,
            _ = tokio::time::sleep(retry_delay) => {},
        }
        retry_delay = (retry_delay * 2).min(Duration::from_secs(30));
    }
}
