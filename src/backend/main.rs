mod repositories;
mod routes;
mod usecases;
mod utils;

use std::{env, net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};

use tokio::net::TcpListener;
use vaultemort::NetworkConfig;

use crate::{
    repositories::{agent, persistent_node},
    routes::build_router,
    utils::app_state::AppState,
};

const DEFAULT_PORT: u16 = 8000;
const DEFAULT_VOLUME_PATH: &str = "./data";
const DEFAULT_FRONTEND_DIR: &str = "./public";

#[tokio::main]
async fn main() {
    let port = env::var("PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);

    let volume_path = env::var("PERSISTENT_VOLUME_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(DEFAULT_VOLUME_PATH));

    let frontend_dir =
        env::var("FRONTEND_DIRECTORY").unwrap_or_else(|_| DEFAULT_FRONTEND_DIR.to_owned());

    let mdns = env::args().skip(1).any(|arg| arg == "--mdns");

    let network = NetworkConfig {
        check_timeout: Duration::from_secs(15),
        mdns,
        ..Default::default()
    };

    let state = new_app_state(volume_path, network);
    match persistent_node::list(&state.volume_path) {
        Ok(nodes) => {
            for node in nodes {
                let storage = persistent_node::vault_storage(&state.volume_path, &node.id);
                agent::start(
                    &state.agents,
                    &node.id,
                    node.token,
                    storage,
                    state.network.clone(),
                )
                .await;
            }
        }
        Err(error) => eprintln!("persistent nodes not started: {error:?}"),
    }

    let app = build_router(state.clone(), frontend_dir);
    let address = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = TcpListener::bind(address).await.expect("bind server port");

    println!("hogvaults listening on http://{address}");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("run server");

    agent::stop_all(&state.agents).await;
}

// support
fn new_app_state(volume_path: PathBuf, network: NetworkConfig) -> AppState {
    AppState {
        volume_path,
        agents: Arc::default(),
        network,
        request_times: Arc::default(),
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}
