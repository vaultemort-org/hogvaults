mod main;

use std::sync::Mutex;

use keyring::{Entry, Error as KeyringError};
use serde::{Deserialize, Serialize};

const KEYRING_SERVICE: &str = "org.vaultemort.hogvaults";
const KEYRING_USER: &str = "saved-connections";

// All connections share one keyring entry, so concurrent read-modify-write updates must take turns.
static UPDATES: Mutex<()> = Mutex::new(());

pub use main::{forget, keyring_entry, list, read, save};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SavedConnection {
    pub name: String,
    pub token: String,
    pub peers: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyring::mock::{self, MockCredential};

    mod forget;
    mod list;
    mod read;
    mod save;

    fn mock_entry() -> Entry {
        let credential = mock::default_credential_builder()
            .build(None, KEYRING_SERVICE, KEYRING_USER)
            .unwrap();

        Entry::new_with_credential(credential)
    }

    fn connection(name: &str) -> SavedConnection {
        SavedConnection {
            name: name.to_owned(),
            token: format!("{name}-token"),
            peers: vec!["a".repeat(64)],
        }
    }
}
