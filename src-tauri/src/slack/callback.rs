//! The listener Slack sends the browser back to: `http://localhost:<port>/slack?code=…&state=…`. It listens on the
//! loopback addresses only, IPv4 and IPv6, since a browser may resolve `localhost` to either.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use super::PORTS;

/// How often the listener looks for a connection and for a cancel.
const TICK: Duration = Duration::from_millis(100);
/// How long a connected browser has to send its request.
const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// The most of a request that is read; the request line comes first.
const MAX_REQUEST: usize = 8192;

const PAGE: &str = "<!doctype html><meta charset=utf-8><title>Harness</title>\
<body style=\"font:16px -apple-system,sans-serif;margin:4em\"><p>Slack has answered. You can close this tab and go back to Harness.</p>";

pub struct Listener {
    sockets: Vec<TcpListener>,
    port: u16,
}

/// Listens on the first of PORTS that is free.
pub fn bind() -> Result<Listener, String> {
    for port in PORTS {
        let Ok(v4) = TcpListener::bind(("127.0.0.1", port)) else {
            continue;
        };
        let sockets: Vec<_> = [Some(v4), TcpListener::bind(("::1", port)).ok()]
            .into_iter()
            .flatten()
            .collect();
        for s in &sockets {
            s.set_nonblocking(true).map_err(|e| e.to_string())?;
        }
        return Ok(Listener { sockets, port });
    }
    Err(format!(
        "Ports {} to {} are all in use, so Slack could not send the browser back to Harness. Close what uses them and try again.",
        PORTS[0],
        PORTS[PORTS.len() - 1]
    ))
}

impl Listener {
    pub fn redirect_uri(&self) -> String {
        format!("http://localhost:{}/slack", self.port)
    }

    /// The query of the first request for `/slack`, waiting until `deadline` or until `cancelled` says so. Any other
    /// request (a favicon) gets a 404 and the wait goes on.
    pub fn wait(
        &self,
        deadline: Instant,
        cancelled: impl Fn() -> bool,
    ) -> Result<HashMap<String, String>, String> {
        while Instant::now() < deadline {
            if cancelled() {
                return Err("Slack sign-in was cancelled.".into());
            }
            for socket in &self.sockets {
                if let Ok((stream, _)) = socket.accept() {
                    if let Some(query) = answer(stream) {
                        return Ok(query);
                    }
                }
            }
            std::thread::sleep(TICK);
        }
        Err("Slack did not send the browser back in time. Try again.".into())
    }
}

/// Reads one request from `stream` and answers it: the page for `/slack`, a 404 for anything else.
fn answer(mut stream: TcpStream) -> Option<HashMap<String, String>> {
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
    let query = query(request.lines().next().unwrap_or_default());
    let response = match query {
        Some(_) => format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{PAGE}", PAGE.len()),
        None => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string(),
    };
    let _ = stream.write_all(response.as_bytes());
    query
}

/// The query of a request line `GET /slack?… HTTP/1.1`, decoded; None for any other request.
pub fn query(request_line: &str) -> Option<HashMap<String, String>> {
    let mut parts = request_line.split(' ');
    let (method, target) = (parts.next()?, parts.next()?);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if method != "GET" || path != "/slack" {
        return None;
    }
    let pairs = query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| p.split_once('=').unwrap_or((p, "")));
    Some(pairs.map(|(k, v)| (decode(k), decode(v))).collect())
}

/// Percent-decodes `s`, with `+` as a space, as a form-encoded query has it.
fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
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
