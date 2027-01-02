//! Requests to Google's APIs.

use harness_core::curl::quote;
use serde_json::Value;

/// The longest a request may take, in seconds; a file is at most `MAX_DOWNLOAD` bytes.
const MAX_TIME: u32 = 60;
const MAX_DOWNLOAD: u32 = 20_000_000;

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

/// Calls to Google as one account. `send` sends a request and gives its answer: `send` below, or a test's own.
pub struct Google<'a> {
    pub token: String,
    pub send: &'a dyn Fn(&Request) -> Result<Vec<u8>, String>,
}

impl Google<'_> {
    pub fn get(&self, url: &str, query: &[(&str, &str)]) -> Result<Value, String> {
        json(&self.download(url, query)?)
    }

    pub fn download(&self, url: &str, query: &[(&str, &str)]) -> Result<Vec<u8>, String> {
        (self.send)(&Request { method: "GET", url: crate::oauth::authorize_url(url, query), token: Some(self.token.clone()), body: Body::None })
    }

    pub fn change(&self, method: &'static str, url: &str, body: Value) -> Result<Value, String> {
        json(&(self.send)(&Request { method, url: url.into(), token: Some(self.token.clone()), body: Body::Json(body) })?)
    }
}

pub fn json(answer: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(answer).map_err(|_| "Google's answer could not be read.".into())
}

/// Sends `request` with curl; the answer, or what Google said was wrong.
pub fn send(request: &Request) -> Result<Vec<u8>, String> {
    let out = harness_core::curl::run(&config(request))?;
    if !out.status.success() {
        return Err("Could not reach Google.".into());
    }
    answer(out.stdout)
}

/// curl's config for the request: HTTPS only, with the HTTP status on a line of its own after the answer.
pub fn config(request: &Request) -> String {
    let mut config = format!(
        "url = {}\nproto = \"=https\"\nmax-time = {MAX_TIME}\nmax-filesize = {MAX_DOWNLOAD}\nsilent\nrequest = {}\nwrite-out = \"\\n%{{http_code}}\"\n",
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

/// Splits the HTTP status `config` asks for off the answer, and turns a refusal into Google's reason.
pub fn answer(mut out: Vec<u8>) -> Result<Vec<u8>, String> {
    let end = out.iter().rposition(|&b| b == b'\n').ok_or("Google's answer could not be read.")?;
    let status = String::from_utf8_lossy(&out[end + 1..]).into_owned();
    out.truncate(end);
    if status.starts_with('2') {
        return Ok(out);
    }
    let error = serde_json::from_slice::<Value>(&out).unwrap_or_default();
    let reason = [&error["error"]["message"], &error["error_description"], &error["error"]].into_iter().find_map(Value::as_str);
    Err(format!("Google refused this: {}", reason.unwrap_or(&format!("error {status}"))))
}
