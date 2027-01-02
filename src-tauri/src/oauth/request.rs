//! A request to a service's API as curl sends it, with the sign-in's token, and why a call gave no answer. Google
//! (google/api.rs) and Microsoft (microsoft/api.rs) send their own.

use harness_core::curl::quote;
use serde_json::Value;

/// The longest a request may take, in seconds.
const MAX_TIME: u32 = 60;
/// The most an answer may be, in bytes: the largest attachment Gmail takes is 25 MB, a third more as it is sent.
const MAX_DOWNLOAD: u32 = 35_000_000;
/// curl's exit code for an answer over `max-filesize`.
pub const TOO_LARGE: i32 = 63;

/// Why a call gave no answer to use. As text, a sentence for the user.
#[derive(Debug, PartialEq)]
pub enum CallError {
    /// The service no longer takes the sign-in, or there is none: the user has to sign in again.
    SignInEnded(String),
    NotFound(String),
    Other(String),
}

impl From<CallError> for String {
    fn from(e: CallError) -> Self {
        match e {
            CallError::SignInEnded(why) | CallError::NotFound(why) | CallError::Other(why) => why,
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

