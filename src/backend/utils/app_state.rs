use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};

use vaultemort::NetworkConfig;

use crate::repositories::agent::Agents;

#[derive(Clone)]
pub struct AppState {
    pub volume_path: PathBuf,
    pub agents: Agents,
    pub network: NetworkConfig,
    pub request_times: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
}
