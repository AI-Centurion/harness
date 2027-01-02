//! Discord's REST API, asked as the signed-in user, and its file servers. Each request waits out Discord's rate limits.

use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;
use ureq::tls::{TlsConfig, TlsProvider};
use ureq::{Agent, Body};

use crate::private_files;
use crate::rate_limits::{self, RateLimits};
use crate::session::Token;

/// Discord's web app in Safari on a Mac, the browser the sign-in window is.
pub const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
/// Discord takes files up to 500 MB; Harness shows up to 100 MiB.
const LARGEST_FILE: u64 = 100 * 1024 * 1024;
const LARGEST_ANSWER: u64 = 50 * 1024 * 1024;
/// How many times a request that met a 429 is sent again.
const RETRIES: usize = 3;

/// Where the helper finds Discord: its servers, or a stand-in in tests.
#[derive(Clone)]
pub struct Endpoints {
    /// The REST API, with its version, without a slash at the end.
    pub api: String,
    /// The gateway's address, with its version and encoding.
    pub gateway: String,
    /// The starts of the addresses files may be downloaded from.
    pub file_servers: Vec<String>,
}

impl Endpoints {
    pub fn discord() -> Endpoints {
        Endpoints {
            api: "https://discord.com/api/v9".into(),
            gateway: "wss://gateway.discord.gg/?v=9&encoding=json".into(),
            file_servers: vec!["https://cdn.discordapp.com/".into(), "https://media.discordapp.net/".into()],
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum RestError {
    /// Discord no longer takes the sign-in: it answered 401.
    SignedOut,
    Failed(String),
}

impl From<RestError> for String {
    fn from(e: RestError) -> String {
        match e {
            RestError::SignedOut => crate::SIGNED_OUT.into(),
            RestError::Failed(why) => why,
        }
    }
}

pub struct Rest {
    agent: Agent,
    endpoints: Endpoints,
    token: Token,
    limits: RateLimits,
}

impl Rest {
    pub fn new(endpoints: Endpoints, token: Token) -> Rest {
        // ring, as elsewhere in the workspace, rather than aws-lc-rs and its C build.
        #[allow(deprecated)]
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        let agent = Agent::config_builder()
            .tls_config(tls)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(30)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .user_agent(USER_AGENT)
            .build()
            .new_agent();
        Rest { agent, endpoints, token, limits: RateLimits::default() }
    }

    pub fn get(&self, path: &str) -> Result<Value, RestError> {
        self.ask("GET", path, None)
    }

    pub fn post(&self, path: &str, body: &Value) -> Result<Value, RestError> {
        self.ask("POST", path, Some(body))
    }

    /// Asks `path` of the API, waiting out the rate limits: a GET without a body, a POST with one. `path` starts with a
    /// slash and may have a query.
    fn ask(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, RestError> {
        let route = format!("{method} {}", path.split('?').next().unwrap_or(path));
        let url = format!("{}{path}", self.endpoints.api);
        for _ in 0..=RETRIES {
            let wait = self.limits.wait_before(&route, Instant::now());
            if wait > rate_limits::LONGEST_WAIT {
                return Err(RestError::Failed("Discord asks Harness to wait before trying again.".into()));
            }
            std::thread::sleep(wait);
            let mut response = self.send(&url, body)?;
            let header = |name: &str| response.headers().get(name).and_then(|v| v.to_str().ok()).map(String::from);
            self.limits.note(&route, header, Instant::now());
            let status = response.status().as_u16();
            let retry_header = response.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(String::from);
            let text = response.body_mut().with_config().limit(LARGEST_ANSWER).read_to_string().unwrap_or_default();
            let answer: Value = if text.is_empty() { Value::Null } else { serde_json::from_str(&text).unwrap_or(Value::Null) };
            match status {
                200..=299 => return Ok(answer),
                401 => return Err(RestError::SignedOut),
                429 => {
                    let wait = rate_limits::retry_after(&answer, retry_header.as_deref());
                    if wait > rate_limits::LONGEST_WAIT {
                        return Err(RestError::Failed("Discord asks Harness to wait before trying again.".into()));
                    }
                    std::thread::sleep(wait);
                }
                _ => return Err(RestError::Failed(refusal(status, &answer))),
            }
        }
        Err(RestError::Failed("Discord kept asking Harness to wait. Try again later.".into()))
    }

    fn send(&self, url: &str, body: Option<&Value>) -> Result<ureq::http::Response<Body>, RestError> {
        let token = self.token.secret();
        let sent = match body {
            None => self.agent.get(url).header("authorization", token).call(),
            Some(body) => {
                let bytes = serde_json::to_vec(body).map_err(|e| RestError::Failed(e.to_string()))?;
                let call = self.agent.post(url).header("authorization", token).header("content-type", "application/json");
                call.send(&bytes[..])
            }
        };
        // ureq's errors name the address, never the headers.
        sent.map_err(|e| RestError::Failed(format!("Could not reach Discord: {e}")))
    }

    /// Saves the file at `url` as `to`, when `url` is on one of Discord's file servers. File servers need no sign-in.
    pub fn download(&self, url: &str, to: &Path) -> Result<(), String> {
        if !self.endpoints.file_servers.iter().any(|server| url.starts_with(server.as_str())) {
            return Err("This file is not on Discord's file servers.".into());
        }
        let mut response = self.agent.get(url).call().map_err(|e| format!("Could not download the file: {e}"))?;
        if !response.status().is_success() {
            return Err(format!("Discord's file server answered {}.", response.status().as_u16()));
        }
        let mut bytes = Vec::new();
        let mut reader = response.body_mut().with_config().limit(LARGEST_FILE).reader();
        reader.read_to_end(&mut bytes).map_err(|e| format!("The file was cut off: {e}"))?;
        private_files::write(to, &bytes).map_err(|e| format!("Could not save the file: {e}"))
    }
}

/// What Discord's refusal says, for the user: its message when it gave one.
fn refusal(status: u16, answer: &Value) -> String {
    match answer["message"].as_str() {
        Some(message) if !message.is_empty() => format!("Discord refused: {message}"),
        _ => format!("Discord answered {status}."),
    }
}
