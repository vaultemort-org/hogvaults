use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use iroh::{EndpointAddr, RelayMode};
use tempfile::TempDir;
use tokio::{sync::mpsc, task::JoinHandle, time};
use tokio_util::sync::CancellationToken;
use vaultemort::{
    NetworkConfig, Storage, SyncOptions, identity,
    usecases::{
        add_admin::{self, add_admin_usecase},
        generate_admin::{self, generate_admin_usecase},
        generate_member_id::{self, generate_member_id_usecase},
        publish_vault::{self, Operation, Publication, publish_vault_usecase},
        remove_admin::{self, remove_admin_usecase},
        start_agent::{self, AgentEvent, SyncMode, start_agent_usecase},
    },
};

use crate::{
    repositories::agent::{self, Agents},
    utils::{
        admin_auth::{self, SignedAdminRequest},
        validation, vaultemort_adapter,
    },
    utils::{api_error::ApiError, app_state::AppState},
};

pub(crate) struct TestVolume {
    directory: TempDir,
    pub path: PathBuf,
    pub replica: Storage,
    pub agents: Agents,
    pub network: NetworkConfig,
    pub root_token: String,
}

pub(crate) struct TestMember {
    pub id: String,
    pub token: String,
}

pub(crate) struct TestPeer {
    pub replica: Storage,
    pub address: EndpointAddr,
    pub shutdown: CancellationToken,
    pub task: JoinHandle<start_agent::UsecaseResult>,
}

pub(crate) fn volume() -> TestVolume {
    let directory = tempfile::tempdir().unwrap();
    let root = generate_admin_usecase(generate_admin::RawParams {
        token: None,
        network: offline_network(),
    })
    .unwrap();

    let path = directory.path().join("nodes");
    std::fs::create_dir(&path).unwrap();

    TestVolume {
        path,
        replica: Storage::file(directory.path().join("root.json")),
        agents: Default::default(),
        directory,
        network: offline_network(),
        root_token: identity::token(&root),
    }
}

pub(crate) fn offline_network() -> NetworkConfig {
    NetworkConfig {
        mdns: false,
        dns: false,
        relay: RelayMode::Disabled,
        bind: vec!["127.0.0.1:0".parse().unwrap()],
        probe_port: 0,
        check_timeout: Duration::from_secs(2),
        ..Default::default()
    }
}

pub(crate) async fn member(volume: &TestVolume) -> TestMember {
    let member = generate_member_id_usecase(generate_member_id::RawParams {
        token: Some(volume.root_token.clone()),
        storage: volume.replica.clone(),
        sync: SyncOptions::new(volume.network.clone()),
        add_to: None,
    })
    .await
    .unwrap();

    TestMember {
        id: identity::id(&member).to_string(),
        token: identity::token(&member),
    }
}

pub(crate) async fn delegated_admin(volume: &TestVolume) -> TestMember {
    let admin = member(volume).await;
    add_admin_usecase(add_admin::RawParams {
        token: Some(volume.root_token.clone()),
        storage: volume.replica.clone(),
        sync: SyncOptions::new(volume.network.clone()),
        id: admin.id.clone(),
    })
    .await
    .unwrap();

    admin
}

pub(crate) async fn revoke_admin(volume: &TestVolume, admin: &TestMember) {
    remove_admin_usecase(remove_admin::RawParams {
        token: Some(volume.root_token.clone()),
        storage: volume.replica.clone(),
        sync: SyncOptions::new(volume.network.clone()),
        id: admin.id.clone(),
    })
    .await
    .unwrap();
}

pub(crate) async fn seed(volume: &TestVolume, operations: Vec<Operation>) -> Publication {
    publish(volume, &volume.replica, operations).await
}

pub(crate) async fn create_vault(volume: &TestVolume) -> Publication {
    seed(volume, seed_operations()).await
}

pub(crate) fn rejection<T>(result: Result<T, ApiError>) -> ApiError {
    result.err().expect("expected the request to be rejected")
}

pub(crate) async fn seeded_peer(volume: &TestVolume) -> TestPeer {
    let node = member(volume).await;
    let path = volume.directory.path().join(format!("{}.json", node.id));
    let replica = Storage::file(path);
    publish(volume, &replica, seed_operations()).await;

    start_peer(volume, node, replica).await
}

// Use cases sync from peers, so tests prepare the root replica offline and then serve it.
pub(crate) async fn serve(volume: &mut TestVolume) -> TestPeer {
    let node = member(volume).await;
    let peer = start_peer(volume, node, volume.replica.clone()).await;
    volume.network.peers = vec![peer.address.clone()];
    volume.network.check_timeout = Duration::from_secs(10);

    peer
}

pub(crate) fn app_state(volume: &TestVolume) -> AppState {
    AppState {
        volume_path: volume.path.clone(),
        agents: volume.agents.clone(),
        network: volume.network.clone(),
        request_times: Default::default(),
    }
}

pub(crate) async fn online_vault(volume: &mut TestVolume) -> TestPeer {
    let peer = seeded_peer(volume).await;
    volume.network.peers = vec![peer.address.clone()];
    volume.network.check_timeout = Duration::from_secs(10);
    volume.replica = Storage::memory();
    vaultemort_adapter::sync(
        &volume.replica,
        volume.network.clone(),
        volume.root_token.clone(),
    )
    .await
    .unwrap();

    peer
}

pub(crate) async fn stop_agent(agent: TestPeer) {
    agent.shutdown.cancel();
    agent.task.await.unwrap().unwrap();
}

pub(crate) async fn wait_for_agent_address(agents: &Agents, token: &str) -> EndpointAddr {
    let topic = validation::token_topic(token);
    time::timeout(Duration::from_secs(5), async {
        loop {
            let mut network =
                agent::add_local_persistent_nodes_to_network(offline_network(), agents, topic)
                    .await;
            if let Some(address) = network.peers.pop() {
                return address;
            }

            time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap()
}

pub(crate) fn sign_admin_auth(token: &str, action: &str, payload: &str) -> String {
    let member = identity::parse_token(Some(token)).unwrap();
    let root = validation::token_root(token).to_owned();
    let peers: Vec<String> = Vec::new();
    let topic = validation::token_topic(token).to_owned();
    let vault_id = identity::vault_id(&member);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let message =
        admin_auth::signing_message(action, &root, &peers, &topic, &vault_id, timestamp, payload);
    let record = identity::sign_for_member(&member, message.as_bytes());

    serde_json::to_string(&SignedAdminRequest {
        root,
        peers,
        topic,
        vault_id,
        action: action.to_owned(),
        payload: payload.to_owned(),
        timestamp,
        signer: record.signer.to_string(),
        signature: record.signature,
    })
    .unwrap()
}

// support
fn seed_operations() -> Vec<Operation> {
    vec![Operation::Set("/app/SEED".to_owned(), "seed".to_owned())]
}

// Endpoints sharing one key cannot connect, so each peer serves the vault as its own member.
async fn start_peer(volume: &TestVolume, node: TestMember, replica: Storage) -> TestPeer {
    let shutdown = CancellationToken::new();
    let (address_sender, mut address_receiver) = mpsc::unbounded_channel();
    let task = tokio::spawn(start_agent_usecase(start_agent::RawParams {
        token: Some(node.token),
        storage: replica.clone(),
        sync: SyncOptions {
            network: volume.network.clone(),
            shutdown: shutdown.clone(),
            report: Arc::new(move |event| {
                if let AgentEvent::Listening { address, .. } = event {
                    let _ = address_sender.send(address);
                }
            }),
        },
        mode: SyncMode::Live,
        interval: None,
        path: None,
        command: Vec::new(),
    }));

    let address = time::timeout(Duration::from_secs(5), address_receiver.recv())
        .await
        .unwrap()
        .unwrap();

    TestPeer {
        replica,
        address,
        shutdown,
        task,
    }
}

async fn publish(
    volume: &TestVolume,
    replica: &Storage,
    operations: Vec<Operation>,
) -> Publication {
    publish_vault_usecase(publish_vault::RawParams {
        confirm: false,
        token: Some(volume.root_token.clone()),
        storage: replica.clone(),
        sync: SyncOptions::new(volume.network.clone()),
        operations,
        expected_version: None,
    })
    .await
    .unwrap()
}
