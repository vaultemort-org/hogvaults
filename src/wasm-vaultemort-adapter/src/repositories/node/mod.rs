mod main;

use std::{collections::BTreeMap, time::Duration};

use iroh::{Endpoint, EndpointAddr, endpoint::presets};
use n0_future::{BufferedStreamExt, StreamExt, stream, time};

use crate::utils::wasm_error::WasmError;

const NODE_STATUS_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_CONCURRENT_STATUS_CHECKS: usize = 6;

pub use main::probe_status;
