use super::*;

pub fn list(volume_path: &Path) -> Result<Vec<PersistentNode>, ApiError> {
    let mut nodes = Vec::new();
    let entries = match fs::read_dir(volume_path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(nodes),
        Err(error) => {
            return Err(ApiError::internal(format!(
                "failed to list persistent nodes: {error}"
            )));
        }
    };

    for entry in entries.flatten() {
        let token_path = entry.path().join(TOKEN_FILE);
        if !token_path.is_file() {
            continue;
        }

        let token = fs::read_to_string(&token_path).map_err(|error| {
            ApiError::internal(format!("failed to read persistent node token: {error}"))
        })?;

        nodes.push(PersistentNode {
            id: entry.file_name().to_string_lossy().into_owned(),
            token: token.trim().to_owned(),
        });
    }

    nodes.sort_by(|left, right| left.id.cmp(&right.id));

    Ok(nodes)
}

pub fn ids_in_vault(volume_path: &Path, root: &str, topic: &str) -> Result<Vec<String>, ApiError> {
    let nodes = list(volume_path)?;

    let mut ids = Vec::new();
    for node in nodes {
        if validation::token_root(&node.token) == root
            && validation::token_topic(&node.token) == topic
        {
            ids.push(node.id);
        }
    }

    Ok(ids)
}

pub fn write(volume_path: &Path, id: &str, token: &str) -> Result<(), ApiError> {
    let path = volume_path.join(id).join(TOKEN_FILE);

    storage::write_atomic(&path, token.as_bytes(), 0o600)?;

    Ok(())
}

pub fn delete(volume_path: &Path, id: &str) -> Result<(), ApiError> {
    let directory = volume_path.join(id);

    if let Err(error) = fs::remove_dir_all(directory)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        return Err(ApiError::internal(format!(
            "failed to delete persistent node: {error}"
        )));
    }

    Ok(())
}

pub fn vault_storage(volume_path: &Path, id: &str) -> Storage {
    let path = volume_path.join(id).join(VAULT_FILE);
    Storage::file(path)
}
