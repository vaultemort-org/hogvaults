mod main;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use iroh::EndpointAddr;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use vaultemort::{NetworkConfig, Storage};

use crate::utils::{
    api_error::ApiError,
    validation,
    vaultemort_adapter::{self, AgentExit},
};

pub use main::{add_local_persistent_nodes_to_network, start, stop, stop_all};

pub struct RunningAgent {
    topic: String,
    address: Arc<Mutex<Option<EndpointAddr>>>,
    shutdown: CancellationToken,
    task: JoinHandle<()>,
}

pub type Agents = Arc<tokio::sync::Mutex<HashMap<String, RunningAgent>>>;
