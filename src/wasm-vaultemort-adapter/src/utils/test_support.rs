use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use vaultemort::{
    NetworkConfig, Storage, SyncOptions, identity,
    usecases::{
        add_admin::{self, add_admin_usecase},
        generate_admin::{self, generate_admin_usecase},
        generate_member_id::{self, generate_member_id_usecase},
        publish_vault::{self, Operation, Publication, publish_vault_usecase},
    },
};

use crate::utils::wasm_error::WasmError;

static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(0);

struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub(crate) struct TestVault {
    _file: TempFile,
    pub replica: Storage,
    pub root_id: String,
    pub root_token: String,
}

pub(crate) struct TestMember {
    pub id: String,
    pub token: String,
}

pub(crate) fn offline_network() -> NetworkConfig {
    NetworkConfig {
        mdns: false,
        dns: false,
        relay: iroh::RelayMode::Disabled,
        ..NetworkConfig::default()
    }
}

pub(crate) fn test_vault() -> TestVault {
    let root = generate_admin_usecase(generate_admin::RawParams {
        token: None,
        network: offline_network(),
    })
    .unwrap();
    let id = NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed);
    let file_path = std::env::temp_dir().join(format!(
        "hogvaults-wasm-test-{}-{id}.json",
        std::process::id()
    ));

    TestVault {
        replica: Storage::file(file_path.clone()),
        _file: TempFile(file_path),
        root_id: identity::id(&root).to_string(),
        root_token: identity::token(&root),
    }
}

pub(crate) async fn member(vault: &TestVault) -> TestMember {
    let member = generate_member_id_usecase(generate_member_id::RawParams {
        token: Some(vault.root_token.clone()),
        storage: vault.replica.clone(),
        sync: SyncOptions::new(offline_network()),
        add_to: None,
    })
    .await
    .unwrap();

    TestMember {
        id: identity::id(&member).to_string(),
        token: identity::token(&member),
    }
}

pub(crate) async fn delegated_admin(vault: &TestVault) -> TestMember {
    let admin = member(vault).await;
    add_admin_usecase(add_admin::RawParams {
        token: Some(vault.root_token.clone()),
        storage: vault.replica.clone(),
        sync: SyncOptions::new(offline_network()),
        id: admin.id.clone(),
    })
    .await
    .unwrap();

    admin
}

pub(crate) async fn seed(vault: &TestVault, operations: Vec<Operation>) -> Publication {
    publish_vault_usecase(publish_vault::RawParams {
        confirm: false,
        token: Some(vault.root_token.clone()),
        storage: vault.replica.clone(),
        sync: SyncOptions::new(offline_network()),
        operations,
        expected_version: None,
    })
    .await
    .unwrap()
}

pub(crate) fn rejection<T>(result: Result<T, WasmError>) -> WasmError {
    result.err().expect("expected the request to be rejected")
}
