//! A tiny HTTP transport abstraction so every external client (OpenRouter, Readwise, Zotero, Google,
//! AnkiConnect) can be driven by an in-memory handler in tests — the Rust counterpart of
//! `httpx.MockTransport` used throughout the Python tests.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

impl HttpRequest {
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: "GET".into(),
            url: url.into(),
            headers: Vec::new(),
            body: None,
        }
    }

    pub fn post_json(url: impl Into<String>, body: &Value) -> Self {
        Self {
            method: "POST".into(),
            url: url.into(),
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: Some(serde_json::to_vec(body).unwrap_or_default()),
        }
    }

    pub fn post_form(url: impl Into<String>, form: &[(&str, &str)]) -> Self {
        let body = form_urlencoded(form);
        Self {
            method: "POST".into(),
            url: url.into(),
            headers: vec![(
                "Content-Type".into(),
                "application/x-www-form-urlencoded".into(),
            )],
            body: Some(body.into_bytes()),
        }
    }

    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.retain(|(k, _)| !k.eq_ignore_ascii_case(name));
        self.headers.push((name.to_string(), value.into()));
        self
    }

    pub fn header_value(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Request body parsed as JSON (tests).
    pub fn json(&self) -> Value {
        self.body
            .as_deref()
            .and_then(|b| serde_json::from_slice(b).ok())
            .unwrap_or(Value::Null)
    }

    /// Query parameters of the URL, in order (tests).
    pub fn query(&self) -> Vec<(String, String)> {
        reqwest::Url::parse(&self.url)
            .map(|u| {
                u.query_pairs()
                    .map(|(k, v)| (k.into_owned(), v.into_owned()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// URL without the query string (tests).
    pub fn path_url(&self) -> &str {
        self.url.split('?').next().unwrap_or(&self.url)
    }
}

#[derive(Debug, Clone, Default)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn new(status: u16) -> Self {
        Self {
            status,
            ..Default::default()
        }
    }

    pub fn json(status: u16, v: &Value) -> Self {
        Self {
            status,
            headers: vec![("content-type".into(), "application/json".into())],
            body: serde_json::to_vec(v).unwrap_or_default(),
        }
    }

    pub fn bytes(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            headers: vec![("content-type".into(), content_type.into())],
            body: body.into(),
        }
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn parse_json(&self) -> Result<Value, String> {
        serde_json::from_slice(&self.body).map_err(|e| e.to_string())
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// `httpx.Response.raise_for_status()` message.
    pub fn status_error(&self, url: &str) -> Option<String> {
        if self.is_success() {
            return None;
        }
        let kind = match self.status {
            400..=499 => "Client error",
            500..=599 => "Server error",
            300..=399 => "Redirect response",
            _ => "Informational response",
        };
        Some(format!(
            "{kind} '{} {}' for url '{url}'",
            self.status,
            reason_phrase(self.status)
        ))
    }
}

fn reason_phrase(code: u16) -> &'static str {
    reqwest::StatusCode::from_u16(code)
        .ok()
        .and_then(|s| s.canonical_reason())
        .unwrap_or("")
}

/// Network-level failure (connection refused, timeout, ...): `httpx.TransportError`.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{0}")]
pub struct TransportError(pub String);

#[async_trait]
pub trait Transport: Send + Sync {
    async fn send(&self, req: HttpRequest) -> Result<HttpResponse, TransportError>;
}

pub type SharedTransport = Arc<dyn Transport>;

/// Real transport backed by reqwest.
pub struct ReqwestTransport {
    client: reqwest::Client,
}

impl ReqwestTransport {
    pub fn new(timeout: Duration) -> Self {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client }
    }

    pub fn shared(timeout: Duration) -> SharedTransport {
        Arc::new(Self::new(timeout))
    }
}

#[async_trait]
impl Transport for ReqwestTransport {
    async fn send(&self, req: HttpRequest) -> Result<HttpResponse, TransportError> {
        let method = reqwest::Method::from_bytes(req.method.as_bytes())
            .map_err(|e| TransportError(e.to_string()))?;
        let mut rb = self.client.request(method, &req.url);
        for (k, v) in &req.headers {
            rb = rb.header(k, v);
        }
        if let Some(b) = req.body {
            rb = rb.body(b);
        }
        let resp = rb.send().await.map_err(describe_reqwest)?;
        let status = resp.status().as_u16();
        let headers = resp
            .headers()
            .iter()
            .map(|(k, v)| {
                (
                    k.as_str().to_string(),
                    String::from_utf8_lossy(v.as_bytes()).into_owned(),
                )
            })
            .collect();
        let body = resp.bytes().await.map_err(describe_reqwest)?.to_vec();
        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}

fn describe_reqwest(e: reqwest::Error) -> TransportError {
    use std::error::Error as _;
    let mut msg = e.to_string();
    let mut src = e.source();
    while let Some(s) = src {
        msg = format!("{msg}: {s}");
        src = s.source();
    }
    TransportError(msg)
}

type Handler = dyn Fn(&HttpRequest) -> Result<HttpResponse, TransportError> + Send + Sync;

/// In-memory transport for tests (`httpx.MockTransport`).
pub struct MockTransport {
    handler: Box<Handler>,
}

impl MockTransport {
    pub fn shared<F>(f: F) -> SharedTransport
    where
        F: Fn(&HttpRequest) -> Result<HttpResponse, TransportError> + Send + Sync + 'static,
    {
        Arc::new(Self {
            handler: Box::new(f),
        })
    }
}

#[async_trait]
impl Transport for MockTransport {
    async fn send(&self, req: HttpRequest) -> Result<HttpResponse, TransportError> {
        (self.handler)(&req)
    }
}

/// `application/x-www-form-urlencoded` encoding (as httpx/urllib quote_plus).
pub fn form_urlencoded(pairs: &[(&str, &str)]) -> String {
    let mut ser = reqwest::Url::parse("http://x/").ok();
    if let Some(u) = ser.as_mut() {
        let mut qp = u.query_pairs_mut();
        for (k, v) in pairs {
            qp.append_pair(k, v);
        }
    }
    ser.and_then(|u| u.query().map(str::to_string))
        .unwrap_or_default()
}

/// `url` with `params` appended as a query string.
pub fn with_query(url: &str, params: &[(&str, String)]) -> String {
    if params.is_empty() {
        return url.to_string();
    }
    let pairs: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let sep = if url.contains('?') { '&' } else { '?' };
    format!("{url}{sep}{}", form_urlencoded(&pairs))
}

/// One error type for the OpenRouter clients: a transport failure or a non-2xx response.
#[derive(Debug, Clone)]
pub enum CallError {
    Transport(TransportError),
    Status(HttpResponse),
}

impl CallError {
    /// `_describe(e)` of the OpenRouter clients.
    pub fn describe(&self) -> String {
        match self {
            CallError::Transport(e) => e.0.clone(),
            CallError::Status(r) => {
                let msg = r
                    .parse_json()
                    .ok()
                    .and_then(|v| {
                        v.get("error")
                            .and_then(|e| e.get("message"))
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    })
                    .unwrap_or_else(|| r.text().chars().take(300).collect());
                format!("HTTP {}: {msg}", r.status)
            }
        }
    }
}

/// POST with the OpenRouter retry policy: up to 4 attempts, retry on transport error / 5xx / 429 with
/// `2**attempt` backoff (scaled by `backoff_unit`), stop on any other non-2xx.
pub async fn post_with_retry(
    transport: &dyn Transport,
    req: HttpRequest,
    backoff_unit: Duration,
) -> Result<HttpResponse, CallError> {
    let mut last: Option<CallError> = None;
    for attempt in 0..4u32 {
        match transport.send(req.clone()).await {
            Ok(r) if r.status >= 500 || r.status == 429 => last = Some(CallError::Status(r)),
            Ok(r) if !r.is_success() => {
                last = Some(CallError::Status(r));
                break;
            }
            Ok(r) => return Ok(r),
            Err(e) => last = Some(CallError::Transport(e)),
        }
        let delay = backoff_unit * 2u32.pow(attempt);
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
    }
    Err(last.unwrap_or_else(|| CallError::Transport(TransportError("no attempt made".into()))))
}
