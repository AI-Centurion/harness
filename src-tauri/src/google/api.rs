//! Requests to Google's APIs.

use serde_json::Value;

use crate::oauth::request::TOO_LARGE;
pub use crate::oauth::request::{config, Body, CallError, Request};

/// Calls to Google as one account. `send` sends a request and gives its answer: `send` below, or a test's own.
pub struct Google<'a> {
    pub token: String,
    pub send: &'a dyn Fn(&Request) -> Result<Vec<u8>, CallError>,
}

impl Google<'_> {
    pub fn get(&self, url: &str, query: &[(&str, &str)]) -> Result<Value, CallError> {
        json(&self.download(url, query)?)
    }

    pub fn download(&self, url: &str, query: &[(&str, &str)]) -> Result<Vec<u8>, CallError> {
        (self.send)(&Request { method: "GET", url: crate::oauth::authorize_url(url, query), token: Some(self.token.clone()), body: Body::None })
    }

    pub fn change(&self, method: &'static str, url: &str, body: Value) -> Result<Value, CallError> {
        let answer = (self.send)(&Request { method, url: url.into(), token: Some(self.token.clone()), body: Body::Json(body) })?;
        // Some changes are answered with nothing.
        if answer.is_empty() { Ok(Value::Null) } else { json(&answer) }
    }
}

pub fn json(answer: &[u8]) -> Result<Value, CallError> {
    serde_json::from_slice(answer).map_err(|_| unreadable())
}

/// Sends `request` with curl; the answer, or what Google said was wrong.
pub fn send(request: &Request) -> Result<Vec<u8>, CallError> {
    let out = harness_core::curl::run(&config(request))?;
    if !out.status.success() {
        let why = if out.status.code() == Some(TOO_LARGE) { "The file is too large for Harness." } else { "Could not reach Google." };
        return Err(CallError::Other(why.into()));
    }
    answer(out.stdout)
}

/// Splits the HTTP status `config` asks for off the answer, and turns a refusal into Google's reason.
pub fn answer(mut out: Vec<u8>) -> Result<Vec<u8>, CallError> {
    let end = out.iter().rposition(|&b| b == b'\n').ok_or_else(unreadable)?;
    let status = String::from_utf8_lossy(&out[end + 1..]).into_owned();
    out.truncate(end);
    if status.starts_with('2') {
        return Ok(out);
    }
    let error = serde_json::from_slice::<Value>(&out).unwrap_or_default();
    let reason = [&error["error"]["message"], &error["error_description"], &error["error"]].into_iter().find_map(Value::as_str);
    let why = format!("Google refused this: {}", reason.unwrap_or(&format!("error {status}")));
    Err(match status.as_str() {
        "404" => CallError::NotFound(why),
        "401" => CallError::SignInEnded(why),
        _ if error["error"] == "invalid_grant" => CallError::SignInEnded(why),
        _ => CallError::Other(why),
    })
}

fn unreadable() -> CallError {
    CallError::Other("Google's answer could not be read.".into())
}
