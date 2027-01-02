//! Requests to Google's servers with the common headers, retries, errors and cookie rotation (PROTOCOL.md 2.2 to 2.5).

use serde_json::Value;

use super::{Client, now_millis};
use crate::transport::headers::{RequestKind, apply_set_cookies, headers};
use crate::transport::{BrowserIdentity, HttpRequest, HttpResponse, RelayError};
use crate::wire::Message;

pub const JSON_ARRAY: &str = "application/json+protobuf";

/// One request to Google.
pub struct GoogleCall<'a> {
    pub method: &'static str,
    pub url: String,
    pub kind: RequestKind,
    pub extra_headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// The browser that answered the bot check, in place of the usual one.
    pub identity: Option<&'a BrowserIdentity>,
}

impl<'a> GoogleCall<'a> {
    pub fn post_json(url: &str, message: &Message) -> GoogleCall<'a> {
        GoogleCall {
            method: "POST",
            url: url.into(),
            kind: RequestKind::Relay(JSON_ARRAY),
            extra_headers: Vec::new(),
            body: message.to_json().to_string().into_bytes(),
            identity: None,
        }
    }
}

impl Client {
    /// Sends `call`, trying again twice when the server fails. A response that is not 2xx is an error.
    pub fn call_google(&self, call: &GoogleCall) -> Result<HttpResponse, RelayError> {
        let mut attempt = 0;
        loop {
            let response = self
                .http
                .send(self.http_request(call))
                .map_err(RelayError::unreachable)?;
            self.rotate_cookies(&response);
            if (200..300).contains(&response.status) {
                return Ok(response);
            }
            let error = RelayError::from_answer(response.status, &response.body);
            if !error.is_server_failure()
                || attempt == self.timing.retry_waits.len()
                || self.is_stopping()
            {
                return Err(error);
            }
            std::thread::sleep(self.timing.retry_waits[attempt]);
            attempt += 1;
        }
    }

    /// Posts `message` in the JSON array form and reads the answer in that form.
    pub fn post_json(&self, url: &str, message: &Message) -> Result<Value, RelayError> {
        let response = self.call_google(&GoogleCall::post_json(url, message))?;
        if response.body.is_empty() {
            return Ok(Value::Array(Vec::new()));
        }
        serde_json::from_slice(&response.body)
            .map_err(|e| RelayError::unreachable(format!("Google's answer was unreadable: {e}")))
    }

    /// The HTTP request for `call`, with the saved cookies.
    pub fn http_request(&self, call: &GoogleCall) -> HttpRequest {
        let identity = call.identity.cloned().unwrap_or_default();
        let mut all = headers(
            call.kind,
            &identity,
            &self.session().cookies,
            now_millis() / 1000,
        );
        all.extend(call.extra_headers.iter().cloned());
        HttpRequest {
            method: call.method,
            url: call.url.clone(),
            headers: all,
            body: call.body.clone(),
        }
    }

    /// Applies Google's new cookies, unless the response was a redirect.
    fn rotate_cookies(&self, response: &HttpResponse) {
        if (300..400).contains(&response.status) {
            return;
        }
        let this_year = 1970 + now_millis() / 1000 / 31_556_952;
        let changed = apply_set_cookies(
            &mut self.session().cookies,
            response.header_values("set-cookie"),
            this_year,
        );
        if changed {
            self.save_session();
        }
    }
}
