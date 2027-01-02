//! Calls to Microsoft Graph as one account. The access token goes only to Graph's own address: a request to any other
//! address with a token is refused here, and a file's download link, which Graph sends the browser on to, is fetched
//! without it.

use serde_json::Value;

use super::http::{json, Body, CallError, Reply, Request};

/// Where every call with a token goes.
pub const GRAPH: &str = "https://graph.microsoft.com/v1.0/";

/// Calls to Graph as one account. `send` sends a request and gives its answer: `send` below, or a test's own.
pub struct Graph<'a> {
    pub token: String,
    pub send: &'a dyn Fn(&Request) -> Result<Reply, CallError>,
}

impl Graph<'_> {
    /// `path` under Graph's address, or a whole address Graph gave, such as the next page's.
    pub fn get(&self, path_or_link: &str) -> Result<Value, CallError> {
        json(&self.call("GET", path_or_link, Body::None)?.body)
    }

    pub fn post(&self, path: &str, body: Value) -> Result<Value, CallError> {
        let reply = self.call("POST", path, Body::Json(body))?;
        // Some changes are answered with nothing.
        if reply.body.is_empty() { Ok(Value::Null) } else { json(&reply.body) }
    }

    /// The bytes at `path`. A redirect leads to a link that needs no token, so it is followed without one.
    pub fn download(&self, path: &str) -> Result<Vec<u8>, CallError> {
        let reply = self.call("GET", path, Body::None)?;
        let Some(link) = reply.location else { return Ok(reply.body) };
        if !link.starts_with("https://") {
            return Err(CallError::Other("Microsoft sent the file from an address Harness does not trust.".into()));
        }
        Ok((self.send)(&Request { method: "GET", url: link, token: None, body: Body::None })?.body)
    }

    fn call(&self, method: &'static str, path_or_link: &str, body: Body) -> Result<Reply, CallError> {
        (self.send)(&Request { method, url: graph_address(path_or_link)?, token: Some(self.token.clone()), body })
    }
}

/// The Graph address of `path_or_link`; an error for an address elsewhere, which must not get the token.
pub fn graph_address(path_or_link: &str) -> Result<String, CallError> {
    if path_or_link.contains("://") {
        return match path_or_link.starts_with(GRAPH) {
            true => Ok(path_or_link.into()),
            false => Err(CallError::Other("Harness sends its Microsoft sign-in only to Microsoft Graph.".into())),
        };
    }
    Ok(format!("{GRAPH}{}", path_or_link.trim_start_matches('/')))
}
