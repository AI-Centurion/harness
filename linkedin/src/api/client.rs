//! Requests to LinkedIn with the session's cookies and the headers its own page sends, one at a time and spaced out.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::Addresses;
use super::cookies::{self, cookie_header, csrf_token};
use super::failure::{Failure, failure_of};
use crate::http::{Http, HttpRequest};

/// The browser Harness's sign-in window says it is (src-tauri/src/inbox/sign_in_window.rs), so that the session's
/// requests come from the same browser as its sign-in.
const SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

/// How often the helper asks LinkedIn for anything.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    /// The least time between two requests.
    pub between_requests: Duration,
    /// How often the inbox is checked for new messages.
    pub between_checks: Duration,
    /// The wait after the first failure, doubled after each further one.
    pub first_retry: Duration,
    pub longest_retry: Duration,
}

impl Pace {
    pub fn linkedin() -> Pace {
        Pace {
            between_requests: Duration::from_secs(3),
            between_checks: Duration::from_secs(60),
            first_retry: Duration::from_secs(120),
            longest_retry: Duration::from_secs(30 * 60),
        }
    }
}

pub struct Client {
    http: Arc<dyn Http>,
    pub addresses: Addresses,
    pace: Pace,
    cookies: Mutex<BTreeMap<String, String>>,
    cookies_replaced: AtomicBool,
    /// When the last request went; held while a request waits its turn, so that requests go one at a time.
    last_request: Mutex<Option<Instant>>,
}

impl Client {
    pub fn new(http: Arc<dyn Http>, addresses: Addresses, pace: Pace) -> Client {
        Client {
            http,
            addresses,
            pace,
            cookies: Mutex::default(),
            cookies_replaced: AtomicBool::new(false),
            last_request: Mutex::new(None),
        }
    }

    pub fn set_cookies(&self, cookies: BTreeMap<String, String>) {
        *self.cookies.lock().unwrap() = cookies;
    }

    pub fn cookies(&self) -> BTreeMap<String, String> {
        self.cookies.lock().unwrap().clone()
    }

    /// Whether LinkedIn replaced a session cookie since the last call, so the session should be saved.
    pub fn take_cookies_replaced(&self) -> bool {
        self.cookies_replaced.swap(false, Ordering::SeqCst)
    }

    pub fn get_json(&self, url: &str) -> Result<Value, Failure> {
        self.json(self.request("GET", url, "application/json", vec![]))
    }

    /// LinkedIn's GraphQL queries answer in a format of their own name.
    pub fn get_graphql(&self, url: &str) -> Result<Value, Failure> {
        self.json(self.request("GET", url, "application/graphql", vec![]))
    }

    pub fn post_json(&self, url: &str, body: &Value) -> Result<Value, Failure> {
        let mut request = self.request(
            "POST",
            url,
            "application/json",
            body.to_string().into_bytes(),
        );
        request
            .headers
            .push(("content-type".into(), "text/plain;charset=UTF-8".into()));
        self.json(request)
    }

    /// A photo or file's bytes.
    pub fn get_file(&self, url: &str) -> Result<Vec<u8>, Failure> {
        self.send(self.request("GET", url, "*/*", vec![]))
    }

    fn json(&self, request: HttpRequest) -> Result<Value, Failure> {
        let body = self.send(request)?;
        serde_json::from_slice(&body)
            .map_err(|_| Failure::Other("LinkedIn's answer could not be read.".into()))
    }

    fn request(&self, method: &'static str, url: &str, accept: &str, body: Vec<u8>) -> HttpRequest {
        let mut headers = vec![
            ("user-agent".into(), SAFARI.into()),
            ("accept".into(), accept.into()),
        ];
        if self.addresses.is_own(url) {
            let cookies = self.cookies.lock().unwrap();
            headers.extend([
                ("cookie".into(), cookie_header(&cookies)),
                ("csrf-token".into(), csrf_token(&cookies)),
                ("x-restli-protocol-version".into(), "2.0.0".into()),
                ("x-li-lang".into(), "en_US".into()),
            ]);
        }
        HttpRequest {
            method,
            url: url.into(),
            headers,
            body,
        }
    }

    fn send(&self, request: HttpRequest) -> Result<Vec<u8>, Failure> {
        let own = self.addresses.is_own(&request.url);
        let mut last = self.last_request.lock().unwrap();
        if let Some(wait) = last.map(|at| self.pace.between_requests.saturating_sub(at.elapsed())) {
            std::thread::sleep(wait);
        }
        let sent = self.http.send(request);
        *last = Some(Instant::now());
        drop(last);
        let response = sent.map_err(Failure::Other)?;
        if let Some(failure) = failure_of(&response) {
            // A media server's refusal says nothing about the session.
            let status = response.status;
            return Err(if own {
                failure
            } else {
                Failure::Other(format!(
                    "LinkedIn's file server answered with error {status}."
                ))
            });
        }
        if own {
            let replaced: Vec<&str> = response.header_values("set-cookie").collect();
            if cookies::take_replaced(&mut self.cookies.lock().unwrap(), &replaced) {
                self.cookies_replaced.store(true, Ordering::SeqCst);
            }
        }
        Ok(response.body)
    }
}
