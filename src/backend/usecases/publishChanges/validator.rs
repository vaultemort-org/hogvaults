use super::*;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChangeOperation {
    Set { path: String, value: String },
    Delete { path: String },
    SetLabel { id: String, label: String },
    RemoveLabel { id: String },
    AddMember { path: String, id: String },
    RemoveMember { path: String, id: String },
}

pub struct RawParams {
    pub token: Option<String>,
    pub network: NetworkConfig,
    pub agents: Agents,
    pub expected_admins_version: u64,
    pub expected_version: u64,
    pub operations: Vec<ChangeOperation>,
}

pub(super) struct Params {
    pub token: String,
    pub replica: Storage,
    pub network: NetworkConfig,
    pub expected_admins_version: u64,
    pub expected_version: u64,
    pub operations: Vec<ChangeOperation>,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, ApiError> {
    let token = validation::required_token(raw_params.token)?;
    let network = agent::add_local_persistent_nodes_to_network(
        raw_params.network,
        &raw_params.agents,
        &token,
    )
    .await;
    let replica = vault::sync_to_memory(network.clone(), &token).await?;
    vault::require_admin(&replica, &token).await?;

    if raw_params.operations.is_empty() {
        return Err(ApiError::BadRequest(
            "At least one queued change is required.".to_owned(),
        ));
    }

    for change in &raw_params.operations {
        validate_change(change)?;
    }

    Ok(Params {
        token,
        replica,
        network,
        expected_admins_version: raw_params.expected_admins_version,
        expected_version: raw_params.expected_version,
        operations: raw_params.operations,
    })
}

// support
fn validate_change(change: &ChangeOperation) -> Result<(), ApiError> {
    match change {
        ChangeOperation::Set { path, value } => {
            validate_path(path)?;

            if value.contains(['\n', '\r']) {
                return Err(ApiError::BadRequest(
                    "Multiline secret values are not supported.".to_owned(),
                ));
            }
        }
        ChangeOperation::Delete { path } => validate_path(path)?,
        ChangeOperation::AddMember { path, id } | ChangeOperation::RemoveMember { path, id } => {
            if path != "/" {
                let directory = path
                    .strip_suffix('/')
                    .ok_or_else(|| ApiError::BadRequest("Invalid member path.".to_owned()))?;
                validate_path(directory)?;
            }

            validate_id(id)?;
        }
        ChangeOperation::SetLabel { id, label } => {
            validate_id(id)?;

            if label.trim().is_empty() || label.trim().chars().count() > 80 {
                return Err(ApiError::BadRequest(
                    "Labels must contain 1 to 80 characters.".to_owned(),
                ));
            }
        }
        ChangeOperation::RemoveLabel { id } => validate_id(id)?,
    }

    Ok(())
}

fn validate_id(id: &str) -> Result<(), ApiError> {
    validation::member_id(id)?;
    id.parse::<EndpointId>()
        .map_err(|_| ApiError::BadRequest("Invalid member node ID.".to_owned()))?;

    Ok(())
}

fn validate_path(path: &str) -> Result<(), ApiError> {
    let Some(segments) = path.strip_prefix('/') else {
        return Err(ApiError::BadRequest("Invalid secret path.".to_owned()));
    };

    for segment in segments.split('/') {
        let allowed = segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'));
        if !allowed || matches!(segment, "" | "." | "..") {
            return Err(ApiError::BadRequest("Invalid secret path.".to_owned()));
        }
    }

    Ok(())
}
