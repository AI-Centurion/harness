//! Requests to Microsoft Graph and to Microsoft's sign-in, sent with curl, and what their answers mean.

use std::time::Duration;

use harness_core::curl::quote;
use serde_json::Value;

/// The longest a request may take, in seconds.
const MAX_TIME: u32 = 60;
/// The most an answer may be, in bytes: Teams shares larger files as links, which Harness downloads up to this size.
const MAX_DOWNLOAD: u32 = 100_000_000;
/// curl's exit code for an answer over `max-filesize`.
const TOO_LARGE: i32 = 63;
/// How long to wait when Graph asks for a pause but says not how long.
const DEFAULT_PAUSE: Duration = Duration::from_secs(30);

/// Why a call gave no answer to use. As text, a sentence for the user.
#[derive(Debug, PartialEq)]
pub enum CallError {
    /// Microsoft no longer takes the sign-in, or there is none: the user has to sign in again.
    SignInEnded(String),
    NotFound(String),
    /// Graph asks Harness to wait this long before calling again.
    Throttled(Duration),
    Other(String),
}

impl From<CallError> for String {
    fn from(e: CallError) -> Self {
        match e {
            CallError::SignInEnded(why) | CallError::NotFound(why) | CallError::Other(why) => why,
            CallError::Throttled(pause) => format!("Microsoft asked Harness to wait {} seconds before reading again.", pause.as_secs()),
        }
    }
}

impl From<String> for CallError {
    fn from(why: String) -> Self {
        CallError::Other(why)
    }
}

pub enum Body {
    None,
    Json(Value),
    Form(Vec<(&'static str, String)>),
}

pub struct Request {
    pub method: &'static str,
    pub url: String,
    pub token: Option<String>,
    pub body: Body,
}

/// What came back: the body, and where a redirect leads, which is not followed.
#[derive(Debug, Default, PartialEq)]
pub struct Reply {
    pub body: Vec<u8>,
    pub location: Option<String>,
}

pub fn json(answer: &[u8]) -> Result<Value, CallError> {
    serde_json::from_slice(answer).map_err(|_| unreadable())
}

/// Sends `request` with curl; the answer, or what Microsoft said was wrong.
pub fn send(request: &Request) -> Result<Reply, CallError> {
    let out = harness_core::curl::run(&config(request))?;
    if !out.status.success() {
        let why = if out.status.code() == Some(TOO_LARGE) { "The file is too large for Harness." } else { "Could not reach Microsoft." };
        return Err(CallError::Other(why.into()));
    }
    answer(out.stdout)
}

/// curl's config for the request: HTTPS only, redirects not followed, and after the answer three lines of its own:
/// where a redirect leads, the `Retry-After` header and the HTTP status.
pub fn config(request: &Request) -> String {
    let mut config = format!(
        "url = {}\nproto = \"=https\"\nmax-time = {MAX_TIME}\nmax-filesize = {MAX_DOWNLOAD}\nsilent\nrequest = {}\nwrite-out = \"\\n%{{redirect_url}}\\n%header{{retry-after}}\\n%{{http_code}}\"\n",
        quote(&request.url),
        request.method
    );
    if let Some(token) = &request.token {
        config += &format!("header = {}\n", quote(&format!("Authorization: Bearer {token}")));
    }
    match &request.body {
        Body::None => {}
        Body::Json(body) => config += &format!("header = \"Content-Type: application/json\"\ndata-raw = {}\n", quote(&body.to_string())),
        Body::Form(fields) => {
            for (name, value) in fields {
                config += &format!("data-urlencode = {}\n", quote(&format!("{name}={value}")));
            }
        }
    }
    config
}

/// Splits the three lines `config` asks for off the answer, and turns a refusal into Microsoft's reason.
pub fn answer(mut out: Vec<u8>) -> Result<Reply, CallError> {
    let mut lines = Vec::new();
    for _ in 0..3 {
        let end = out.iter().rposition(|&b| b == b'\n').ok_or_else(unreadable)?;
        lines.push(String::from_utf8_lossy(&out[end + 1..]).trim().to_string());
        out.truncate(end);
    }
    let (status, retry_after, location) = (&lines[0], &lines[1], &lines[2]);
    if status.starts_with('2') {
        return Ok(Reply { body: out, location: None });
    }
    if status.starts_with('3') && !location.is_empty() {
        return Ok(Reply { body: Vec::new(), location: Some(location.clone()) });
    }
    if status == "429" || status == "503" {
        return Err(CallError::Throttled(retry_after.parse().map(Duration::from_secs).unwrap_or(DEFAULT_PAUSE)));
    }
    let error = serde_json::from_slice::<Value>(&out).unwrap_or_default();
    let reason = [&error["error"]["message"], &error["error_description"], &error["error"]].into_iter().find_map(Value::as_str);
    let why = format!("Microsoft refused this: {}", reason.unwrap_or(&format!("error {status}")));
    Err(match status.as_str() {
        "404" => CallError::NotFound(why),
        "401" => CallError::SignInEnded(why),
        _ if error["error"] == "invalid_grant" => CallError::SignInEnded(why),
        _ => CallError::Other(why),
    })
}

fn unreadable() -> CallError {
    CallError::Other("Microsoft's answer could not be read.".into())
}
