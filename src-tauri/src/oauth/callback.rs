//! The listener a service sends the browser back to after its consent page: `http://localhost:<port><path>?code=…`.
//! It listens on the loopback addresses only, IPv4 and IPv6, since a browser may resolve `localhost` to either.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};


/// How often the listener looks for a connection and for a cancel.
const TICK: Duration = Duration::from_millis(100);
/// How long a connected browser has to send its request.
const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// The most of a request that is read; the request line comes first.
const MAX_REQUEST: usize = 8192;

/// Where one service sends the browser back: the ports registered with it, tried in order until one is free, and the
/// path. `service` and `activity` ("sign-in") name it in what the user reads.
pub struct Redirect {
    pub service: &'static str,
    pub activity: &'static str,
    pub ports: &'static [u16],
    pub path: &'static str,
}

pub struct Listener {
    sockets: Vec<TcpListener>,
    port: u16,
    redirect: &'static Redirect,
    start_page: Option<StartPage>,
}

/// A page the listener also answers with, for a service that must be sent a form rather than opened by a link.
struct StartPage {
    path: &'static str,
    html: String,
}

/// Listens on the first of the redirect's ports that is free.
pub fn bind(redirect: &'static Redirect) -> Result<Listener, String> {
    let ports = redirect.ports;
    for &port in ports {
        let Ok(v4) = TcpListener::bind(("127.0.0.1", port)) else { continue };
        let sockets: Vec<_> = [Some(v4), TcpListener::bind(("::1", port)).ok()].into_iter().flatten().collect();
        for s in &sockets {
            s.set_nonblocking(true).map_err(|e| e.to_string())?;
        }
        return Ok(Listener { sockets, port, redirect, start_page: None });
    }
    Err(format!(
        "Ports {} to {} are all in use, so {} could not send the browser back to Harness. Close what uses them and try again.",
        ports[0],
        ports[ports.len() - 1],
        redirect.service
    ))
}

impl Listener {
    pub fn redirect_uri(&self) -> String {
        format!("http://localhost:{}{}", self.port, self.redirect.path)
    }

    /// Answers a GET of `path` with `html` while `wait` runs; the address to open.
    pub fn serve_start_page(&mut self, path: &'static str, html: String) -> String {
        self.start_page = Some(StartPage { path, html });
        format!("http://localhost:{}{path}", self.port)
    }

    /// The query of the first request for the redirect's path, waiting until `deadline` or until `cancelled` says so. Any other
    /// request (the start page, a favicon) is answered and the wait goes on.
    pub fn wait(&self, deadline: Instant, cancelled: impl Fn() -> bool) -> Result<HashMap<String, String>, String> {
        while Instant::now() < deadline {
            if cancelled() {
                return Err(format!("{} {} was cancelled.", self.redirect.service, self.redirect.activity));
            }
            for socket in &self.sockets {
                if let Ok((stream, _)) = socket.accept() {
                    if let Some(query) = answer(stream, self.redirect, self.start_page.as_ref()) {
                        return Ok(query);
                    }
                }
            }
            std::thread::sleep(TICK);
        }
        Err(format!("{} did not send the browser back in time. Try again.", self.redirect.service))
    }
}

/// Reads one request from `stream` and answers it: a page saying the service has answered for the redirect's path, the
/// start page for its own, a 404 for anything else.
fn answer(mut stream: TcpStream, redirect: &Redirect, start_page: Option<&StartPage>) -> Option<HashMap<String, String>> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    let mut buf = vec![0u8; MAX_REQUEST];
    let mut len = 0;
    while len < buf.len() && !buf[..len].windows(2).any(|w| w == b"\r\n") {
        match stream.read(&mut buf[len..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => len += n,
        }
    }
    let request = String::from_utf8_lossy(&buf[..len]);
    let request_line = request.lines().next().unwrap_or_default();
    let answered = query(request_line, redirect.path);
    let page = match &answered {
        Some(_) => Some(page(redirect.service)),
        None => start_page.filter(|p| query(request_line, p.path).is_some()).map(|p| p.html.clone()),
    };
    let response = match page {
        Some(page) => {
            format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len())
        }
        None => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string(),
    };
    let _ = stream.write_all(response.as_bytes());
    answered
}

fn page(service: &str) -> String {
    format!(
        "<!doctype html><meta charset=utf-8><title>Harness</title><body style=\"font:16px -apple-system,sans-serif;margin:4em\">\
<p>{service} has answered. You can close this tab and go back to Harness.</p>"
    )
}

/// The query of a request line `GET <path>?… HTTP/1.1`, decoded; None for any other request.
pub fn query(request_line: &str, path_wanted: &str) -> Option<HashMap<String, String>> {
    let mut parts = request_line.split(' ');
    let (method, target) = (parts.next()?, parts.next()?);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if method != "GET" || path != path_wanted {
        return None;
    }
    let pairs = query.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').unwrap_or((p, "")));
    Some(pairs.map(|(k, v)| (decode(k), decode(v))).collect())
}

/// Percent-decodes `s`, with `+` as a space, as a form-encoded query has it.
fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                i += 1;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
