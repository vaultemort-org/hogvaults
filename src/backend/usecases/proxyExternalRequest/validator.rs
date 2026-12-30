use super::*;

const ALLOWED_METHODS: [&str; 4] = ["GET", "POST", "DELETE", "PATCH"];
const ALLOWED_HOSTS: [&str; 2] = ["api.fly.io", "api.planetscale.com"];
const FORBIDDEN_HEADERS: [&str; 9] = [
    "host",
    "connection",
    "content-length",
    "transfer-encoding",
    "upgrade",
    "keep-alive",
    "te",
    "trailer",
    "proxy-authorization",
];

pub struct RawParams {
    pub auth: Option<String>,
    pub network: NetworkConfig,
    pub agents: Agents,
    pub request: ExternalHttpRequest,
}

pub(super) struct Params {
    pub request: ExternalHttpRequest,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, ApiError> {
    let payload = canonical_request_hash(&raw_params.request);
    let verified = admin_auth::verify(raw_params.auth, "proxy_external_request", &payload)?;
    let network = agent::add_local_persistent_nodes_to_network(
        raw_params.network,
        &raw_params.agents,
        &verified.topic,
    )
    .await;
    let replica = vault::sync_to_memory(network, &verified.sync_token).await?;
    vault::require_admin(&replica, &verified.sync_token, &verified.signer).await?;

    validate_method(&raw_params.request.method)?;
    validate_url(&raw_params.request.url)?;
    validate_headers(&raw_params.request.headers)?;

    Ok(Params {
        request: raw_params.request,
    })
}

// support
// Must match proxySigningPayload in src/frontend/src/features.ts.
fn canonical_request_hash(request: &ExternalHttpRequest) -> String {
    let mut hasher = Sha256::new();
    hash_field(&mut hasher, &request.method);
    hasher.update(b"\n");
    hash_field(&mut hasher, &request.url);
    hasher.update(b"\n");

    let mut headers: Vec<(String, &str)> = Vec::new();
    for (name, value) in &request.headers {
        headers.push((name.to_ascii_lowercase(), value.as_str()));
    }
    headers.sort();

    hasher.update(headers.len().to_string().as_bytes());
    hasher.update(b"\n");
    for (name, value) in headers {
        hash_field(&mut hasher, &name);
        hasher.update(b"=");
        hash_field(&mut hasher, value);
        hasher.update(b"\n");
    }

    hash_field(&mut hasher, &request.body);
    hex::encode(hasher.finalize())
}

fn hash_field(hasher: &mut Sha256, value: &str) {
    hasher.update(value.len().to_string().as_bytes());
    hasher.update(b":");
    hasher.update(value.as_bytes());
}

fn validate_method(method: &str) -> Result<(), ApiError> {
    if !ALLOWED_METHODS.contains(&method) {
        return Err(ApiError::BadRequest(
            "HTTP method is not allowed.".to_owned(),
        ));
    }

    Ok(())
}

fn validate_url(raw_url: &str) -> Result<(), ApiError> {
    let parsed = Url::parse(raw_url)
        .map_err(|_| ApiError::BadRequest("External request URL is invalid.".to_owned()))?;

    if parsed.scheme() != "https" {
        return Err(ApiError::BadRequest(
            "External requests must use https.".to_owned(),
        ));
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(ApiError::BadRequest(
            "External request URL must not contain credentials.".to_owned(),
        ));
    }

    if parsed.port().is_some_and(|port| port != 443) {
        return Err(ApiError::BadRequest(
            "External request port is not allowed.".to_owned(),
        ));
    }

    let Some(host) = parsed.host_str() else {
        return Err(ApiError::BadRequest(
            "External request URL must include a host.".to_owned(),
        ));
    };

    if !ALLOWED_HOSTS.contains(&host) {
        return Err(ApiError::BadRequest(format!(
            "External host '{host}' is not allowed."
        )));
    }

    Ok(())
}

fn validate_headers(headers: &BTreeMap<String, String>) -> Result<(), ApiError> {
    let mut seen = HashSet::new();
    for (name, value) in headers {
        let lower = name.to_ascii_lowercase();
        if !seen.insert(lower.clone()) {
            return Err(ApiError::BadRequest(format!(
                "Duplicate HTTP header '{name}' is not allowed."
            )));
        }

        if FORBIDDEN_HEADERS.contains(&lower.as_str()) {
            return Err(ApiError::BadRequest(format!(
                "Header '{name}' is not allowed."
            )));
        }

        HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| ApiError::BadRequest("Invalid HTTP header name.".to_owned()))?;

        HeaderValue::from_str(value)
            .map_err(|_| ApiError::BadRequest("Invalid HTTP header value.".to_owned()))?;
    }

    Ok(())
}
