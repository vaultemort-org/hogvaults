pub(crate) mod get_health_usecase;
pub(crate) mod get_readiness_usecase;
pub(crate) mod get_token_usage_usecase;

pub(crate) enum UsecaseResult<Payload, ParamError, Error> {
    Success(Payload),
    InvalidParams(ParamError),
    Failure(Error),
}
