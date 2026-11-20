use tokio::sync::OwnedSemaphorePermit;

use crate::{AppState, repositories::vault, utils::api_error::ApiError};

const MAX_ACCESSORS_PER_REQUEST: usize = 100;
const MAX_ACCESSOR_LENGTH: usize = 128;

pub(crate) struct RawParams {
    pub(crate) token: Option<String>,
    pub(crate) accessors: Vec<String>,
}

pub(crate) struct Params {
    pub(crate) token: String,
    pub(crate) accessors: Vec<String>,
    pub(crate) scan_permit: OwnedSemaphorePermit,
}

#[derive(Debug, PartialEq)]
pub(crate) enum ParamError {
    MissingToken,
    InvalidAccessors,
    NotTokenListAdministrator,
    AuditQueryRunning,
}

pub(crate) async fn parse_params(
    state: &AppState,
    raw_params: RawParams,
) -> Result<Result<Params, ParamError>, ApiError> {
    let Some(token) = raw_params.token.filter(|token| !token.is_empty()) else {
        return Ok(Err(ParamError::MissingToken));
    };

    let accessors = raw_params.accessors;
    if accessors.is_empty()
        || accessors.len() > MAX_ACCESSORS_PER_REQUEST
        || !accessors.iter().all(|accessor| is_valid_accessor(accessor))
    {
        return Ok(Err(ParamError::InvalidAccessors));
    }

    if !vault::can_list_token_accessors(state, &token).await? {
        return Ok(Err(ParamError::NotTokenListAdministrator));
    }

    let Ok(scan_permit) = state.audit_jobs.clone().try_acquire_owned() else {
        return Ok(Err(ParamError::AuditQueryRunning));
    };

    Ok(Ok(Params {
        token,
        accessors,
        scan_permit,
    }))
}

// support
fn is_valid_accessor(accessor: &str) -> bool {
    !accessor.is_empty()
        && accessor.len() <= MAX_ACCESSOR_LENGTH
        && accessor
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}
