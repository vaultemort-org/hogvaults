use axum::http::StatusCode;
use std::collections::HashMap;
use tokio::sync::OwnedSemaphorePermit;

use super::{
    utils::{UsageResponse, scan_audit_log},
    validator::{ParamError, Params, RawParams, parse_params},
};
use crate::{
    AppState,
    repositories::{audit_log, vault},
    usecases,
    utils::api_error::ApiError,
};

pub(crate) type UsecaseResult = usecases::UsecaseResult<UsageResponse, ParamError, ApiError>;

pub(crate) async fn get_token_usage_usecase(
    state: &AppState,
    raw_params: RawParams,
) -> UsecaseResult {
    let params = match parse_params(state, raw_params).await {
        Ok(Ok(params)) => params,
        Ok(Err(param_error)) => return UsecaseResult::InvalidParams(param_error),
        Err(error) => return UsecaseResult::Failure(error),
    };

    let Params {
        token,
        accessors,
        scan_permit,
    } = params;
    let accessors_by_hash = match get_accessors_by_audit_hash(state, &token, accessors).await {
        Ok(accessors_by_hash) => accessors_by_hash,
        Err(error) => return UsecaseResult::Failure(error),
    };
    let payload = match scan_recent_audit_log(state, scan_permit, accessors_by_hash).await {
        Ok(usage) => usage,
        Err(error) => return UsecaseResult::Failure(error),
    };

    UsecaseResult::Success(payload)
}

// support
async fn get_accessors_by_audit_hash(
    state: &AppState,
    token: &str,
    accessors: Vec<String>,
) -> Result<HashMap<String, String>, ApiError> {
    let mut accessors_by_hash = HashMap::new();
    for accessor in accessors {
        let hash = vault::get_audit_hash(state, token, &accessor).await?;
        accessors_by_hash.insert(hash, accessor);
    }

    Ok(accessors_by_hash)
}

async fn scan_recent_audit_log(
    state: &AppState,
    scan_permit: OwnedSemaphorePermit,
    accessors_by_hash: HashMap<String, String>,
) -> Result<UsageResponse, ApiError> {
    let audit_path = state.audit_path.clone();

    tokio::task::spawn_blocking(move || {
        let _permit = scan_permit;
        let log = audit_log::read_recent(&audit_path)?;

        Ok::<_, std::io::Error>(scan_audit_log(
            &log.bytes,
            log.is_truncated,
            &accessors_by_hash,
        ))
    })
    .await
    .map_err(|_| {
        ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Unable to read token history",
        )
    })?
    .map_err(|_| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "Audit log unavailable. Enable the file audit device first.",
        )
    })
}
