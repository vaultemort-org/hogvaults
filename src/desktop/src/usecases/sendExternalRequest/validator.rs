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
    pub request: ExternalHttpRequest,
}

pub(super) struct Params {
    pub request: ExternalHttpRequest,
}

pub(super) async fn parse_params(raw_params: RawParams) -> Result<Params, String> {
    validate_method(&raw_params.request.method)?;
    validate_url(&raw_params.request.url)?;
    validate_headers(&raw_params.request.headers)?;

    Ok(Params {
        request: raw_params.request,
    })
}

// support
fn validate_method(method: &str) -> Result<(), String> {
    if !ALLOWED_METHODS.contains(&method) {
        return Err("HTTP method is not allowed.".to_owned());
    }

    Ok(())
}

fn validate_url(raw_url: &str) -> Result<(), String> {
    let parsed = Url::parse(raw_url).map_err(|_| "External request URL is invalid.".to_owned())?;

    if parsed.scheme() != "https" {
        return Err("External requests must use https.".to_owned());
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("External request URL must not contain credentials.".to_owned());
    }

    if parsed.port().is_some_and(|port| port != 443) {
        return Err("External request port is not allowed.".to_owned());
    }

    let Some(host) = parsed.host_str() else {
        return Err("External request URL must include a host.".to_owned());
    };

    if !ALLOWED_HOSTS.contains(&host) {
        return Err(format!("External host '{host}' is not allowed."));
    }

    Ok(())
}

fn validate_headers(headers: &BTreeMap<String, String>) -> Result<(), String> {
    let mut seen = HashSet::new();
    for (name, value) in headers {
        let lower = name.to_ascii_lowercase();
        if !seen.insert(lower.clone()) {
            return Err(format!("Duplicate HTTP header '{name}' is not allowed."));
        }

        if FORBIDDEN_HEADERS.contains(&lower.as_str()) {
            return Err(format!("Header '{name}' is not allowed."));
        }

        HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| "Invalid HTTP header name.".to_owned())?;

        HeaderValue::from_str(value).map_err(|_| "Invalid HTTP header value.".to_owned())?;
    }

    Ok(())
}
