use super::*;

pub fn keyring_entry() -> Result<Entry, String> {
    let entry = Entry::new(KEYRING_SERVICE, KEYRING_USER)
        .map_err(|error| format!("Could not open the system keyring: {error}"))?;

    Ok(entry)
}

pub fn list(entry: &Entry) -> Result<Vec<SavedConnection>, String> {
    let encoded = match entry.get_password() {
        Ok(encoded) => encoded,
        Err(KeyringError::NoEntry) => return Ok(Vec::new()),
        Err(error) => {
            return Err(format!(
                "Could not read saved connections from the system keyring: {error}"
            ));
        }
    };

    let connections = serde_json::from_str(&encoded)
        .map_err(|error| format!("Could not parse saved connections: {error}"))?;

    Ok(connections)
}

pub fn read(entry: &Entry, name: &str) -> Result<Option<SavedConnection>, String> {
    let connections = list(entry)?;

    let connection = connections
        .into_iter()
        .find(|connection| connection.name == name);

    Ok(connection)
}

pub fn save(entry: &Entry, connection: SavedConnection) -> Result<(), String> {
    let _update = UPDATES.lock().unwrap();

    let mut connections = list(entry)?;

    connections.retain(|saved| saved.name != connection.name);
    connections.push(connection);
    connections.sort_by(|left, right| left.name.cmp(&right.name));

    write(entry, &connections)?;

    Ok(())
}

pub fn forget(entry: &Entry, name: &str) -> Result<(), String> {
    let _update = UPDATES.lock().unwrap();

    let mut connections = list(entry)?;

    connections.retain(|saved| saved.name != name);

    write(entry, &connections)?;

    Ok(())
}

// support
fn write(entry: &Entry, connections: &[SavedConnection]) -> Result<(), String> {
    let encoded = serde_json::to_string(connections)
        .map_err(|error| format!("Could not encode saved connections: {error}"))?;

    entry
        .set_password(&encoded)
        .map_err(|error| format!("Could not save connections to the system keyring: {error}"))?;

    Ok(())
}
