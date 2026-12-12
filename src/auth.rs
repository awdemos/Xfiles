use axum::{
    extract::{Request, State},
    http::{header, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::sync::Arc;

/// Compare two tokens without early-exiting on the first differing byte.
fn constant_time_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Authentication configuration.
#[derive(Debug, Clone, Default)]
pub struct AuthConfig {
    /// API key required for proxy and admin endpoints.
    pub api_key: Option<String>,
    /// Optional token required for WebSocket agent connections.
    pub agent_token: Option<String>,
}

impl AuthConfig {
    pub fn from_env() -> Self {
        Self {
            api_key: std::env::var("XFILES_API_KEY").ok(),
            agent_token: std::env::var("XFILES_AGENT_TOKEN").ok(),
        }
    }

    /// True when at least one credential is configured.
    pub fn is_configured(&self) -> bool {
        self.api_key.is_some() || self.agent_token.is_some()
    }
}

/// Tower middleware that enforces bearer-token auth on protected routes.
pub async fn api_key_middleware(
    State(config): State<Arc<AuthConfig>>,
    request: Request,
    next: Next,
) -> Response {
    // CORS preflight requests carry no credentials
    if request.method() == Method::OPTIONS {
        return next.run(request).await;
    }

    // Public routes
    let path = request.uri().path();
    if path == "/health" || path == "/metrics" {
        return next.run(request).await;
    }

    // WebSocket routes: never blanket-skipped. Require the agent token when
    // one is configured; otherwise require the API key; if neither is
    // configured the connection is rejected (fail-closed).
    if path.starts_with("/ws/") {
        let valid = match (&config.agent_token, &config.api_key) {
            (Some(token), _) => {
                header_bearer(request.headers()).map(|h| constant_time_eq(h, token)).unwrap_or(false)
            }
            (None, Some(key)) => {
                header_bearer(request.headers()).map(|h| constant_time_eq(h, key)).unwrap_or(false)
            }
            (None, None) => false,
        };
        if !valid {
            return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
        }
        return next.run(request).await;
    }

    if let Some(ref key) = config.api_key {
        let valid = header_bearer(request.headers())
            .map(|h| constant_time_eq(h, key))
            .unwrap_or(false);

        if !valid {
            return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
        }
    }

    next.run(request).await
}

/// Extract the bearer token from an Authorization header.
fn header_bearer(headers: &axum::http::HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
}

/// WebSocket-specific auth check. Fail-closed: requires the agent token
/// when configured, otherwise falls back to the API key, and rejects
/// when neither is configured.
pub fn check_agent_token(config: &AuthConfig, headers: &axum::http::HeaderMap) -> bool {
    match &config.agent_token {
        Some(token) => header_bearer(headers)
            .map(|h| constant_time_eq(h, token))
            .unwrap_or(false),
        None => match &config.api_key {
            Some(key) => header_bearer(headers)
                .map(|h| constant_time_eq(h, key))
                .unwrap_or(false),
            None => false,
        },
    }
}
