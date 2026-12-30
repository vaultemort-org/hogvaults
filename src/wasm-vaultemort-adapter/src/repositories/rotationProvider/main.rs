use super::*;

const PROVIDERS: &[RotationProvider] = &[fly::provider(), planetscale::provider()];

pub fn find(id: &str) -> Result<&'static RotationProvider, WasmError> {
    for provider in PROVIDERS {
        if provider.id == id {
            return Ok(provider);
        }
    }

    Err(WasmError::BadRequest(
        "Unsupported rotation provider.".to_owned(),
    ))
}
