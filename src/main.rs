
use axum::{
extract::{ConnectInfo, Query, State},
    http::StatusCode,
    response::Html,
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use moka::future::Cache;
use reqwest::header::{LOCATION, SERVER};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, Semaphore};

// --------------------------------------------------
// APPLICATION START
// --------------------------------------------------

#[tokio::main]
async fn main() {
    let state = AppState {
        cache: Cache::builder()
            .max_capacity(10_000)
            .time_to_live(Duration::from_secs(60))
            .build(),

        semaphore: Arc::new(Semaphore::new(20)),

        rate_limiter: Arc::new(Mutex::new(TokenBucket {
            tokens: 30.0,
            last_refill: Instant::now(),
        })),
ip_rate_limiter: Arc::new(Mutex::new(HashMap::new())),
    };

let app = Router::new()
    .route("/", get(home))
    .route("/check", get(check_website))
    .route("/analyze", post(analyze_website))
    .route("/status", get(status_api))
    .route("/health", get(health_api))
    .with_state(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .expect("Failed to bind server");

    println!("SiteGuard running at http://127.0.0.1:3000");
axum::serve(
    listener,
    app.into_make_service_with_connect_info::<SocketAddr>(),
)
.await
.expect("Server failed");
}

// --------------------------------------------------
// APPLICATION STATE AND RATE LIMITER
// --------------------------------------------------

#[derive(Clone)]
struct AppState {
    cache: Cache<String, CheckResponse>,
    semaphore: Arc<Semaphore>,
    rate_limiter: Arc<Mutex<TokenBucket>>,
ip_rate_limiter: Arc<Mutex<HashMap<IpAddr, TokenBucket>>>,
}

struct TokenBucket {
    tokens: f64,
    last_refill: Instant,
}

async fn allow_request(state: &AppState) -> bool {
    let mut bucket = state.rate_limiter.lock().await;

    let elapsed = bucket.last_refill.elapsed().as_secs_f64();

    // Refill at 2 tokens per second.
    bucket.tokens = (bucket.tokens + elapsed * 2.0).min(30.0);
    bucket.last_refill = Instant::now();

    if bucket.tokens >= 1.0 {
        bucket.tokens -= 1.0;
        true
    } else {
        false
    }
}
async fn allow_ip_request(state: &AppState, ip: IpAddr) -> bool {
    let mut limiters = state.ip_rate_limiter.lock().await;

    let bucket = limiters.entry(ip).or_insert(TokenBucket {
        tokens: 30.0,
        last_refill: Instant::now(),
    });

    let elapsed = bucket.last_refill.elapsed().as_secs_f64();

    // Refill at 0.5 tokens per second = 30 requests per minute.
    bucket.tokens = (bucket.tokens + elapsed * 0.5).min(30.0);
    bucket.last_refill = Instant::now();

    if bucket.tokens >= 1.0 {
        bucket.tokens -= 1.0;
        true
    } else {
        false
    }
}

// --------------------------------------------------
// DATA STRUCTURES
// --------------------------------------------------

#[derive(Deserialize)]
struct CheckRequest {
    url: String,
}

#[derive(Deserialize)]
struct AnalyzeRequest {
    check: CheckResponse,
}

#[derive(Serialize, Deserialize, Clone)]
struct CheckResponse {
    received_url: String,
    final_url: String,
    reachable: bool,
    status_code: Option<u16>,
    server: Option<String>,
    response_time_ms: u128,
    reason: Option<String>,
    cached: bool,
    timestamp_utc: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusApiResponse {
    url: String,
    reachable: bool,
    status_code: Option<u16>,
    response_time_ms: u128,
    final_url: String,
    server: Option<String>,
    checked_at: String,
    cached: bool,

    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}


#[derive(Serialize)]
struct ApiError {
    error: String,
    message: String,
}
#[derive(Serialize)]
struct AnalyzeResponse {
    explanation: String,
}

#[derive(Serialize)]
struct OllamaRequest {
    model: String,
    stream: bool,
    messages: Vec<OllamaMessage>,
    options: OllamaOptions,
}

#[derive(Serialize)]
struct OllamaMessage {
    role: String,
    content: String,
}

#[derive(Serialize)]
struct OllamaOptions {
    num_ctx: u32,
    num_predict: u32,
}

#[derive(Deserialize)]
struct OllamaResponse {
    message: OllamaResponseMessage,
}

#[derive(Deserialize)]
struct OllamaResponseMessage {
    content: String,
}

// --------------------------------------------------
// HOME PAGE
// --------------------------------------------------

async fn home() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}
async fn health_api() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok"
    }))
}
// --------------------------------------------------
// WEBSITE CHECKING API
// --------------------------------------------------
async fn status_api(
    State(state): State<AppState>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    Query(params): Query<CheckRequest>,
) -> Result<Json<StatusApiResponse>, (StatusCode, Json<ApiError>)> {

    let start = Instant::now();
    let original_url = params.url.trim().to_string();

    // Rate limit by client IP.
    if !allow_ip_request(&state, address.ip()).await {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            Json(ApiError {
                error: "RATE_LIMITED".to_string(),
                message: "30 requests per minute".to_string(),
            }),
        ));
    }

    // Validate URL format and reject literal private addresses.
    if let Err(reason) = validate_url(&original_url) {

        let blocked = reason.to_lowercase().contains("localhost")
            || reason.to_lowercase().contains("private");

        return Err((
            StatusCode::BAD_REQUEST,
            Json(ApiError {
                error: if blocked {
                    "BLOCKED_TARGET".to_string()
                } else {
                    "INVALID_URL".to_string()
                },
                message: if blocked {
                    "Private and loopback addresses are not allowed".to_string()
                } else {
                    "Only http and https URLs are accepted".to_string()
                },
            }),
        ));
    }

    // Return a cached result when available.
    if let Some(mut cached) = state.cache.get(&original_url).await {
        cached.cached = true;

        return Ok(Json(convert_status_response(cached)));
    }

    // Limit concurrent checks to 20.
    let _permit = state.semaphore.clone()
        .acquire_owned()
        .await
        .map_err(|_| (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ApiError {
                error: "SERVICE_UNAVAILABLE".to_string(),
                message: "Website checker is unavailable".to_string(),
            }),
        ))?;

    // Check cache again after waiting for a permit.
    if let Some(mut cached) = state.cache.get(&original_url).await {
        cached.cached = true;

        return Ok(Json(convert_status_response(cached)));
    }

    // Perform the request with a five-second deadline.
    let result = tokio::time::timeout(
        Duration::from_secs(5),
        fetch_with_safe_redirects(&original_url),
    ).await;

    let response_time = start.elapsed().as_millis();

    let response = match result {

        Ok(Ok((status, server, final_url))) => CheckResponse {
            received_url: original_url.clone(),
            final_url,
            reachable: true,
            status_code: Some(status),
            server,
            response_time_ms: response_time,
            reason: None,
            cached: false,
            timestamp_utc: Utc::now().to_rfc3339(),
        },

        Ok(Err(reason)) => {

            let lower_reason = reason.to_lowercase();

            // DNS resolution can reveal a private destination.
            if lower_reason.contains("private ip")
                || lower_reason.contains("private address")
                || lower_reason.contains("localhost")
            {
                return Err((
                    StatusCode::BAD_REQUEST,
                    Json(ApiError {
                        error: "BLOCKED_TARGET".to_string(),
                        message: "Private and loopback addresses are not allowed".to_string(),
                    }),
                ));
            }

            // The HTTP client's own five-second timeout may fire
            // before the outer timeout.
            if lower_reason.contains("timed out")
                || lower_reason.contains("timeout")
            {
                return Err((
                    StatusCode::GATEWAY_TIMEOUT,
                    Json(ApiError {
                        error: "TIMEOUT".to_string(),
                        message: "No response within 5 seconds".to_string(),
                    }),
                ));
            }

            // An unreachable website is still a valid health result.
            CheckResponse {
                received_url: original_url.clone(),
                final_url: original_url.clone(),
                reachable: false,
                status_code: None,
                server: None,
                response_time_ms: response_time,
                reason: Some(reason),
                cached: false,
                timestamp_utc: Utc::now().to_rfc3339(),
            }
        }

        Err(_) => {
            return Err((
                StatusCode::GATEWAY_TIMEOUT,
                Json(ApiError {
                    error: "TIMEOUT".to_string(),
                    message: "No response within 5 seconds".to_string(),
                }),
            ));
        }
    };

    state.cache
        .insert(original_url, response.clone())
        .await;

    Ok(Json(convert_status_response(response)))
}
fn convert_status_response(
    check: CheckResponse,
) -> StatusApiResponse {

    StatusApiResponse {
        url: check.received_url,
        reachable: check.reachable,
        status_code: check.status_code,
        response_time_ms: check.response_time_ms,
        final_url: check.final_url,
        server: check.server,
        checked_at: check.timestamp_utc,
cached: check.cached,
        reason: check.reason,
    }
}
async fn check_website(
    State(state): State<AppState>,
    Query(params): Query<CheckRequest>,
) -> (StatusCode, Json<CheckResponse>) {
    let start = Instant::now();
    let original_url = params.url.trim().to_string();

    // Rate limiting.
    if !allow_request(&state).await {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(CheckResponse {
                received_url: original_url.clone(),
                final_url: original_url,
                reachable: false,
                status_code: None,
                server: None,
                response_time_ms: 0,
                reason: Some("Rate limit exceeded. Please try again.".to_string()),
                cached: false,
                timestamp_utc: Utc::now().to_rfc3339(),
            }),
        );
    }

    // Validate the supplied URL.
    if let Err(reason) = validate_url(&original_url) {
        return (
            StatusCode::BAD_REQUEST,
            Json(CheckResponse {
                received_url: original_url.clone(),
                final_url: original_url,
                reachable: false,
                status_code: None,
                server: None,
                response_time_ms: start.elapsed().as_millis(),
                reason: Some(reason),
                cached: false,
                timestamp_utc: Utc::now().to_rfc3339(),
            }),
        );
    }

    // Check cache before making a new HTTP request.
    if let Some(mut cached) = state.cache.get(&original_url).await {
        cached.cached = true;

        return (StatusCode::OK, Json(cached));
    }

    // Limit simultaneous website checks to 20.
    let _permit = match state.semaphore.clone().acquire_owned().await {
        Ok(permit) => permit,
        Err(_) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(CheckResponse {
                    received_url: original_url.clone(),
                    final_url: original_url,
                    reachable: false,
                    status_code: None,
                    server: None,
                    response_time_ms: start.elapsed().as_millis(),
                    reason: Some("Website checker is unavailable".to_string()),
                    cached: false,
                    timestamp_utc: Utc::now().to_rfc3339(),
                }),
            );
        }
    };

    // Check again after acquiring the permit.
    // Another request may have populated the cache while waiting.
    if let Some(mut cached) = state.cache.get(&original_url).await {
        cached.cached = true;

        return (StatusCode::OK, Json(cached));
    }

    // Perform the website request with a 5-second timeout.
    let result = tokio::time::timeout(
        Duration::from_secs(5),
        fetch_with_safe_redirects(&original_url),
    )
    .await;

    let response_time = start.elapsed().as_millis();

    let response = match result {
        Ok(Ok((status, server, final_url))) => CheckResponse {
            received_url: original_url.clone(),
            final_url,
            reachable: true,
            status_code: Some(status),
            server,
            response_time_ms: response_time,
            reason: None,
            cached: false,
            timestamp_utc: Utc::now().to_rfc3339(),
        },

        Ok(Err(reason)) => CheckResponse {
            received_url: original_url.clone(),
            final_url: original_url.clone(),
            reachable: false,
            status_code: None,
            server: None,
            response_time_ms: response_time,
            reason: Some(reason),
            cached: false,
            timestamp_utc: Utc::now().to_rfc3339(),
        },

        Err(_) => CheckResponse {
            received_url: original_url.clone(),
            final_url: original_url.clone(),
            reachable: false,
            status_code: None,
            server: None,
            response_time_ms: response_time,
            reason: Some("Request timed out after 5 seconds".to_string()),
            cached: false,
            timestamp_utc: Utc::now().to_rfc3339(),
        },
    };

    // Store the result for exactly 60 seconds.
    state
        .cache
        .insert(original_url, response.clone())
        .await;

    (StatusCode::OK, Json(response))
}

// --------------------------------------------------
// URL VALIDATION AND SSRF PROTECTION
// --------------------------------------------------

fn validate_url(input: &str) -> Result<(), String> {
    if input.is_empty() {
        return Err("URL cannot be empty".to_string());
    }

    if input.len() > 2048 {
        return Err("URL is too long".to_string());
    }

    let parsed = url::Url::parse(input)
        .map_err(|_| "Invalid URL format".to_string())?;

    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err("Only HTTP and HTTPS URLs are allowed".to_string());
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URLs containing credentials are not allowed".to_string());
    }

    let host = parsed
        .host_str()
        .ok_or("Missing hostname")?;

    if host.eq_ignore_ascii_case("localhost")
        || host.to_lowercase().ends_with(".localhost")
    {
        return Err("Localhost addresses are not allowed".to_string());
    }

    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_private_ip(ip) {
            return Err("Private IP addresses are not allowed".to_string());
        }
    }

    Ok(())
}

fn is_private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_multicast()
        }

        IpAddr::V6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
                || ip.is_multicast()
        }
    }
}

// --------------------------------------------------
// SAFE HTTP CLIENT
// --------------------------------------------------

async fn build_safe_client(
    input: &str,
) -> Result<reqwest::Client, String> {
    let parsed = url::Url::parse(input)
        .map_err(|_| "Invalid URL".to_string())?;

    let host = parsed
        .host_str()
        .ok_or("Missing hostname")?;

    let port = parsed
        .port_or_known_default()
        .ok_or("Missing port")?;

    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none());

    // Validate literal IP addresses.
    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_private_ip(ip) {
            return Err("Private IP address blocked".to_string());
        }
    } else {
        // Resolve DNS and validate every returned IP.
        let addresses: Vec<SocketAddr> =
            tokio::net::lookup_host((host, port))
                .await
                .map_err(|_| "DNS resolution failed".to_string())?
                .collect();

        if addresses.is_empty() {
            return Err("No IP addresses found".to_string());
        }

        for address in &addresses {
            if is_private_ip(address.ip()) {
                return Err(
                    "Hostname resolves to a private IP address".to_string()
                );
            }
        }

        // Pin requests to the validated DNS results.
        builder = builder.resolve_to_addrs(host, &addresses);
    }

    builder
        .build()
        .map_err(|_| "Failed to create HTTP client".to_string())
}

// --------------------------------------------------
// WEBSITE REQUEST AND REDIRECT HANDLING
// --------------------------------------------------

async fn fetch_with_safe_redirects(
    input: &str,
) -> Result<(u16, Option<String>, String), String> {
    let mut current_url = url::Url::parse(input)
        .map_err(|_| "Invalid URL".to_string())?;

    for redirect_count in 0..=3 {
        let current = current_url.as_str().to_string();

        // Create a client with validated DNS resolution.
        let client = build_safe_client(&current).await?;

        // Try HEAD first.
        let mut response = client
            .head(&current)
            .send()
            .await
            .map_err(|e| format!("HTTP request failed: {}", e))?;

        // Some websites do not support HEAD.
        // Fall back to GET when necessary.
        if response.status().as_u16() == 405
            || response.status().as_u16() == 501
        {
            response = client
                .get(&current)
                .send()
                .await
                .map_err(|e| format!("GET request failed: {}", e))?;
        }

        let status = response.status();
        let status_code = status.as_u16();

        // Handle HTTP redirects manually.
        if matches!(status_code, 301 | 302 | 303 | 307 | 308) {
            let location = match response.headers().get(LOCATION) {
                Some(value) => value
                    .to_str()
                    .map_err(|_| "Invalid redirect location".to_string())?
                    .to_string(),

                None => {
                    let server = response
                        .headers()
                        .get(SERVER)
                        .and_then(|v| v.to_str().ok())
                        .map(String::from);

                    return Ok((status_code, server, current));
                }
            };

            if redirect_count == 3 {
                return Err("Maximum of 3 redirects exceeded".to_string());
            }

            // Resolve relative redirect destinations.
            let next_url = current_url
                .join(&location)
                .map_err(|_| "Invalid redirect destination".to_string())?;

            // Validate every redirect destination.
            validate_url(next_url.as_str())?;

            current_url = next_url;
            continue;
        }

        let server = response
            .headers()
            .get(SERVER)
            .and_then(|v| v.to_str().ok())
            .map(String::from);

        return Ok((status_code, server, current));
    }

    Err("Redirect handling failed".to_string())
}

// --------------------------------------------------
// DETERMINISTIC WEBSITE HEALTH REPORT
// --------------------------------------------------

fn generate_base_report(check: &CheckResponse) -> String {
    let website_status = if !check.reachable {
        format!(
            "The website could not be reached. Reason: {}.",
            check.reason
                .as_deref()
                .unwrap_or("Unknown connection error")
        )
    } else {
        match check.status_code {
            Some(code) if (200..300).contains(&code) => {
                format!(
                    "The website is accessible and returned HTTP {}. The request was successful.",
                    code
                )
            }

            Some(401) => {
                "The server responded with HTTP 401. Authentication is required to access the requested resource.".to_string()
            }

            Some(403) => {
                "The server responded with HTTP 403. Access to the requested resource is forbidden.".to_string()
            }

            Some(404) => {
                "The server responded with HTTP 404. The requested page was not found.".to_string()
            }

            Some(429) => {
                "The server responded with HTTP 429. Too many requests were received.".to_string()
            }

            Some(code @ 500..=599) => {
                format!(
                    "The server was reachable but returned HTTP {}. This indicates a server-side error.",
                    code
                )
            }

            Some(code @ 300..=399) => {
                format!(
                    "The server returned HTTP {}. A redirect response was received.",
                    code
                )
            }

            Some(code) => {
                format!(
                    "The server responded with HTTP {}. Review this status code to understand the result.",
                    code
                )
            }

            None => {
                "The website response did not contain an HTTP status code.".to_string()
            }
        }
    };

    let performance = format!(
        "The recorded response time was {} ms. This is the measurement from the website check.",
        check.response_time_ms
    );

    let cache_detail = if check.cached {
        "CACHE: This result was retrieved from the 60-second cache. No new request was sent to the website. The response time and timestamp belong to the original measurement.".to_string()
    } else {
        "CACHE: A new website request was performed. The result was stored in the cache for up to 60 seconds.".to_string()
    };

    let redirect_detail = if check.received_url != check.final_url {
        format!(
            "REDIRECTION: The requested URL {} led to the final URL {}.",
            check.received_url,
            check.final_url
        )
    } else {
        "REDIRECTION: No change in the requested URL was detected.".to_string()
    };

    let mut issues = Vec::new();

    if let Some(code) = check.status_code {
        if code >= 400 {
            issues.push(format!(
                "The HTTP response status was {}.",
                code
            ));
        }
    }

    if let Some(reason) = check.reason.as_deref() {
        issues.push(format!("The checker reported: {}.", reason));
    }

    if check.reachable && check.server.is_none() {
        issues.push(
            "The Server response header was not provided.".to_string()
        );
    }

    if issues.is_empty() {
        issues.push(
            "No immediate HTTP or connection errors were detected.".to_string()
        );
    }

    let possible_issues = format!(
        "{}\n{}\n{}",
        issues.join("\n"),
        cache_detail,
        redirect_detail
    );

    let recommendations = if !check.reachable {
        "Investigate the reported connection, DNS, or timeout error. Verify that the destination is available and correctly configured.".to_string()
    } else {
        match check.status_code {
            Some(200..=299) => {
                "Continue monitoring website availability and response times.".to_string()
            }

            Some(401 | 403) => {
                "Review authentication requirements, access permissions, and security rules.".to_string()
            }

            Some(404) => {
                "Verify that the requested page exists and that the URL path is correct.".to_string()
            }

            Some(429) => {
                "Review rate-limiting rules and request frequency.".to_string()
            }

            Some(500..=599) => {
                "Investigate application errors, server logs, server resources, and dependent services.".to_string()
            }

            Some(300..=399) => {
                "Review the redirect configuration and confirm that the destination URL is correct.".to_string()
            }

            _ => {
                "Review the returned HTTP status and investigate the cause.".to_string()
            }
        }
    };

    format!(
        "WEBSITE STATUS\n{}\n\nPERFORMANCE\n{}\n\nPOSSIBLE ISSUES\n{}\n\nRECOMMENDATIONS\n{}",
        website_status,
        performance,
        possible_issues,
        recommendations
    )
}

// --------------------------------------------------
// AI REPORT VALIDATION
// --------------------------------------------------

fn ai_report_preserves_facts(
    ai_report: &str,
    check: &CheckResponse,
) -> bool {
    let lower = ai_report.to_lowercase();

    let required_headings = [
        "website status",
        "performance",
        "possible issues",
        "recommendations",
    ];

    for heading in required_headings {
        if !lower.contains(heading) {
            return false;
        }
    }

    // Ensure the exact measured response time is preserved.
    let exact_time = format!("{} ms", check.response_time_ms);

    if !ai_report.contains(&exact_time) {
        return false;
    }

    // Ensure the HTTP status is preserved.
    if let Some(code) = check.status_code {
        let exact_status = format!("HTTP {}", code);

        if !ai_report.contains(&exact_status) {
            return false;
        }
    }

    // Ensure cache information is consistent.
    if check.cached {
        if !lower.contains("cache") || !lower.contains("cached") {
            return false;
        }

        if lower.contains("new website request was performed") {
            return false;
        }
    } else {
        if lower.contains("retrieved from the 60-second cache")
            || lower.contains("cache hit")
        {
            return false;
        }

        if !lower.contains("new website request")
            && !lower.contains("fresh check")
        {
            return false;
        }
    }

    // Preserve the actual error reason.
    if let Some(reason) = check.reason.as_deref() {
        if !reason.is_empty() && !ai_report.contains(reason) {
            return false;
        }
    }

    // Preserve URL information.
    if !ai_report.contains(&check.received_url)
        || !ai_report.contains(&check.final_url)
    {
        return false;
    }

    true
}

// --------------------------------------------------
// AI ANALYSIS API - OLLAMA QWEN3
// --------------------------------------------------

async fn analyze_website(
    State(state): State<AppState>,
    Json(params): Json<AnalyzeRequest>,
) -> Result<Json<AnalyzeResponse>, (StatusCode, String)> {
    // Rate limiting.
    if !allow_request(&state).await {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "Rate limit exceeded. Please try again.".to_string(),
        ));
    }

    let check = params.check;

    // Generate the authoritative report using Rust.
    let base_report = generate_base_report(&check);

    let prompt = format!(
        "Rewrite the following website health report in clear, professional language.\n\
         Preserve every technical fact exactly.\n\
         Do not change response time, HTTP status, URLs, cache state, or error information.\n\
         Do not invent measurements or issues.\n\
         Keep these four headings exactly:\n\
         WEBSITE STATUS\n\
         PERFORMANCE\n\
         POSSIBLE ISSUES\n\
         RECOMMENDATIONS\n\
         Return only the final report.\n\n\
         REPORT:\n{}",
        base_report
    );

    let request = OllamaRequest {
        model: "qwen3:4b".to_string(),
        stream: false,

        messages: vec![
            OllamaMessage {
                role: "system".to_string(),
                content:
                    "You are a professional website health analyst. Preserve all supplied technical facts exactly. Do not guess, invent, or modify measurements. Return only the final report."
                        .to_string(),
            },

            OllamaMessage {
                role: "user".to_string(),
                content: prompt,
            },
        ],

        options: OllamaOptions {
            num_ctx: 4096,
            num_predict: 400,
        },
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to create AI client".to_string(),
            )
        })?;

    // Send the report to the local Ollama API.
    let response = client
        .post("http://127.0.0.1:11434/api/chat")
        .json(&request)
        .send()
        .await
        .map_err(|e| {
            (
                StatusCode::BAD_GATEWAY,
                format!("Ollama request failed: {}", e),
            )
        })?;

    if !response.status().is_success() {
        return Err((
            StatusCode::BAD_GATEWAY,
            "AI model returned an error".to_string(),
        ));
    }

    let result: OllamaResponse = response
        .json()
        .await
        .map_err(|_| {
            (
                StatusCode::BAD_GATEWAY,
                "Invalid response from AI model".to_string(),
            )
        })?;

    let ai_report = result.message.content.trim();

    // Accept AI output only if it preserves the supplied facts.
    // Otherwise use the deterministic Rust report.
    let final_report =
        if ai_report_preserves_facts(ai_report, &check) {
            ai_report.to_string()
        } else {
            base_report
        };

    Ok(Json(AnalyzeResponse {
        explanation: final_report,
    }))
}
