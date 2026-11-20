use std::convert::Infallible;

use crate::{AppState, repositories::vault, usecases};

pub(crate) struct VaultHealth {
    pub(crate) is_reachable: bool,
}

pub(crate) type UsecaseResult = usecases::UsecaseResult<VaultHealth, Infallible, Infallible>;

pub(crate) async fn get_health_usecase(state: &AppState) -> UsecaseResult {
    let is_reachable = vault::responds_successfully(state, "/v1/sys/seal-status").await;
    let payload = VaultHealth { is_reachable };

    UsecaseResult::Success(payload)
}
