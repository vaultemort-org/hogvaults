use super::*;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

pub async fn send(request: &ExternalHttpRequest) -> Result<ExternalHttpResponse, ApiError> {
    let client = http_client()?;
    let target_url = url_override::resolve(&request.url);

    let response = execute_request(client, request, &target_url).await?;

    let status = response.status().as_u16();
    let body = read_response_body(response).await?;

    Ok(ExternalHttpResponse { status, body })
}

// support
async fn execute_request(
    client: &Client,
    request: &ExternalHttpRequest,
    target_url: &str,
) -> Result<Response, ApiError> {
    let method = Method::from_bytes(request.method.as_bytes())
        .map_err(|error| ApiError::internal(format!("failed to parse HTTP method: {error}")))?;

    let mut builder = client.request(method, target_url);
    builder = apply_headers(builder, &request.headers)?;

    if !request.body.is_empty() {
        builder = builder.body(request.body.clone());
    }

    let response = builder
        .send()
        .await
        .map_err(|error| ApiError::Provider(format!("External API request failed: {error}")))?;

    Ok(response)
}

fn apply_headers(
    mut builder: RequestBuilder,
    headers: &BTreeMap<String, String>,
) -> Result<RequestBuilder, ApiError> {
    for (name, value) in headers {
        let header_name = HeaderName::from_bytes(name.as_bytes())
            .map_err(|error| ApiError::internal(format!("failed to parse header name: {error}")))?;
        let header_value = HeaderValue::from_str(value).map_err(|error| {
            ApiError::internal(format!("failed to parse header value: {error}"))
        })?;
        builder = builder.header(header_name, header_value);
    }

    Ok(builder)
}

async fn read_response_body(mut response: Response) -> Result<String, ApiError> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| ApiError::Provider(format!("Failed to read external response: {error}")))?
    {
        if bytes.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Err(ApiError::Provider(
                "External API response exceeded size limit.".to_owned(),
            ));
        }

        bytes.extend_from_slice(&chunk);
    }

    let body = String::from_utf8(bytes).map_err(|error| {
        ApiError::Provider(format!("External API returned non-UTF-8 response: {error}"))
    })?;

    Ok(body)
}

fn http_client() -> Result<&'static Client, ApiError> {
    static CRYPTO_INIT: OnceLock<()> = OnceLock::new();
    static CLIENT: OnceLock<Client> = OnceLock::new();

    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }

    CRYPTO_INIT.get_or_init(|| {
        // fly.Dockerfile builds without cmake for aws-lc-sys, so rustls uses ring.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });

    let built = Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .redirect(Policy::none())
        .build()
        .map_err(|error| ApiError::internal(format!("failed to build HTTP client: {error}")))?;
    let _ = CLIENT.set(built);

    Ok(CLIENT.get().expect("client just initialized"))
}
