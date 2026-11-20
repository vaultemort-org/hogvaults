use std::convert::Infallible;

use crate::{AppState, repositories::vault, usecases};

pub(crate) struct VaultReadiness {
    pub(crate) is_ready: bool,
}

pub(crate) type UsecaseResult = usecases::UsecaseResult<VaultReadiness, Infallible, Infallible>;

pub(crate) async fn get_readiness_usecase(state: &AppState) -> UsecaseResult {
    let is_ready = vault::responds_successfully(state, "/v1/sys/health").await;
    let payload = VaultReadiness { is_ready };

    UsecaseResult::Success(payload)
}
