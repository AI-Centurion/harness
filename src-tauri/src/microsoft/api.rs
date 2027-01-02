//! Requests to Microsoft Graph, and to Microsoft's sign-in for tokens.

use serde_json::Value;

use crate::oauth::request::TOO_LARGE;
pub use crate::oauth::request::{config, Body, CallError, Request};

pub const GRAPH: &str = "https://graph.microsoft.com/v1.0";

/// Asks Graph for IDs that stay the same when an email moves to another folder, and for lists in pages of 50.
const PREFER: [&str; 2] = ["Prefer: IdType=\"ImmutableId\"", "Prefer: odata.maxpagesize=50"];

/// Calls to Graph as one account. `send` sends a request and gives its answer: `send` below, or a test's own.
pub struct Graph<'a> {
    pub token: String,
    pub send: &'a dyn Fn(&Request) -> Result<Vec<u8>, CallError>,
}

impl Graph<'_> {
    /// The answer at `path` under Graph's address, such as `/me`.
    pub fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, CallError> {
        json(&self.download(path, query)?)
    }

    pub fn download(&self, path: &str, query: &[(&str, &str)]) -> Result<Vec<u8>, CallError> {
        let url = format!("{GRAPH}{path}");
        self.get_url(if query.is_empty() { url } else { crate::oauth::authorize_url(&url, query) })
    }

    /// The answer at a whole address Graph gave, such as the next page of a list.
    pub fn follow(&self, url: &str) -> Result<Value, CallError> {
        if !url.starts_with(GRAPH) {
            return Err(CallError::Other("Microsoft sent an address outside Graph, so Harness did not follow it.".into()));
        }
        json(&self.get_url(url.into())?)
    }

    fn get_url(&self, url: String) -> Result<Vec<u8>, CallError> {
        (self.send)(&Request { method: "GET", url, token: Some(self.token.clone()), body: Body::None })
    }

    pub fn change(&self, method: &'static str, path: &str, body: Value) -> Result<Value, CallError> {
        let answer = (self.send)(&Request { method, url: format!("{GRAPH}{path}"), token: Some(self.token.clone()), body: Body::Json(body) })?;
        // Some changes are answered with nothing.
        if answer.is_empty() { Ok(Value::Null) } else { json(&answer) }
    }
}

/// `id` as one segment of an address.
pub fn segment(id: &str) -> String {
    crate::oauth::encode(id)
}

pub fn json(answer: &[u8]) -> Result<Value, CallError> {
    serde_json::from_slice(answer).map_err(|_| CallError::Other("Microsoft's answer could not be read.".into()))
}

/// Sends `request` with curl; the answer, or what Microsoft said was wrong.
pub fn send(request: &Request) -> Result<Vec<u8>, CallError> {
    let out = harness_core::curl::run(&with_preferences(request))?;
    if !out.status.success() {
        let why = if out.status.code() == Some(TOO_LARGE) { "The file is too large for Harness." } else { "Could not reach Microsoft." };
        return Err(CallError::Other(why.into()));
    }
    answer(out.stdout)
}

/// curl's config for the request, with `PREFER` on a request to Graph.
pub fn with_preferences(request: &Request) -> String {
    let mut config = config(request);
    if request.url.starts_with(GRAPH) {
        PREFER.iter().for_each(|p| config += &format!("header = {}\n", harness_core::curl::quote(p)));
    }
    config
}

/// Splits the HTTP status `config` asks for off the answer, and turns a refusal into Microsoft's reason. Graph answers
/// 410 when it no longer knows where a list of changes was, which counts as not found.
pub fn answer(mut out: Vec<u8>) -> Result<Vec<u8>, CallError> {
    let unreadable = || CallError::Other("Microsoft's answer could not be read.".into());
    let end = out.iter().rposition(|&b| b == b'\n').ok_or_else(unreadable)?;
    let status = String::from_utf8_lossy(&out[end + 1..]).into_owned();
    out.truncate(end);
    if status.starts_with('2') {
        return Ok(out);
    }
    let error = serde_json::from_slice::<Value>(&out).unwrap_or_default();
    let reason = [&error["error"]["message"], &error["error_description"], &error["error"]].into_iter().find_map(Value::as_str);
    let why = format!("Microsoft refused this: {}", reason.unwrap_or(&format!("error {status}")));
    Err(match status.as_str() {
        "404" | "410" => CallError::NotFound(why),
        "401" => CallError::SignInEnded(why),
        _ if error["error"] == "invalid_grant" => CallError::SignInEnded(why),
        _ => CallError::Other(why),
    })
}
