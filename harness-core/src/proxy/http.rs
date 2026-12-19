//! The proxy's HTTP/1.1: reading a request from a session, sending it on to the API over TLS, and streaming the
//! reply back. One request per connection: the proxy closes each one when its reply ends.

use std::io::{BufRead, BufReader, Cursor, Read, Write};
use std::net::TcpStream;
use std::sync::OnceLock;
use std::time::Duration;

/// The longest request or reply head read, in bytes.
const MAX_HEAD: usize = 64 * 1024;
/// Headers not passed on: the proxy sets the host, the body's length and the connection itself.
const HOP_HEADERS: [&str; 6] = [
    "host",
    "content-length",
    "transfer-encoding",
    "connection",
    "keep-alive",
    "proxy-connection",
];

/// A request as a session sent it, its body read in full.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Request {
    pub method: String,
    pub target: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    /// The request as sent on to `host`: its own headers but the hop ones, and the connection closed after the reply.
    fn forwarded(&self, host: &str) -> Vec<u8> {
        let mut out = format!(
            "{} {} HTTP/1.1\r\nhost: {host}\r\n",
            self.method, self.target
        );
        for (name, value) in self
            .headers
            .iter()
            .filter(|(n, _)| !HOP_HEADERS.contains(&n.to_ascii_lowercase().as_str()))
        {
            out += &format!("{name}: {value}\r\n");
        }
        out += &format!(
            "content-length: {}\r\nconnection: close\r\n\r\n",
            self.body.len()
        );
        let mut bytes = out.into_bytes();
        bytes.extend_from_slice(&self.body);
        bytes
    }
}

/// Where requests go: the API on port 443 over TLS, or a plain server in tests.
pub(super) struct Upstream {
    pub host: String,
    pub port: u16,
    pub tls: bool,
}

impl Upstream {
    pub fn anthropic() -> Upstream {
        Upstream {
            host: "api.anthropic.com".into(),
            port: 443,
            tls: true,
        }
    }

    fn connect(&self) -> Result<Box<dyn Stream>, String> {
        let tcp = TcpStream::connect((self.host.as_str(), self.port)).map_err(|e| e.to_string())?;
        // A long answer can pause between events while the model thinks.
        tcp.set_read_timeout(Some(Duration::from_secs(15 * 60)))
            .map_err(|e| e.to_string())?;
        if !self.tls {
            return Ok(Box::new(tcp));
        }
        let connector = connector().as_ref().map_err(String::clone)?;
        Ok(Box::new(
            connector
                .connect(&self.host, tcp)
                .map_err(|e| e.to_string())?,
        ))
    }
}

trait Stream: Read + Write + Send {}
impl<T: Read + Write + Send> Stream for T {}

/// The TLS client, built once. A vendored OpenSSL has no certificates of its own, so it reads the system's.
fn connector() -> &'static Result<openssl::ssl::SslConnector, String> {
    static CONNECTOR: OnceLock<Result<openssl::ssl::SslConnector, String>> = OnceLock::new();
    CONNECTOR.get_or_init(|| {
        let mut builder = openssl::ssl::SslConnector::builder(openssl::ssl::SslMethod::tls())
            .map_err(|e| e.to_string())?;
        let found = ["/etc/ssl/cert.pem", "/etc/ssl/certs/ca-certificates.crt"]
            .into_iter()
            .find(|f| std::path::Path::new(f).is_file());
        if let Some(file) = found {
            builder.set_ca_file(file).map_err(|e| e.to_string())?;
        }
        Ok(builder.build())
    })
}

/// Sends `request` to `upstream` and streams the reply to `client`, its connection marked closed. An error means
/// nothing reached `client`; one after the reply started ends the reply where it got to.
pub(super) fn relay(
    request: &Request,
    upstream: &Upstream,
    client: &mut impl Write,
) -> Result<(), String> {
    let mut server = upstream.connect()?;
    server
        .write_all(&request.forwarded(&upstream.host))
        .map_err(|e| e.to_string())?;
    let (head, rest) = read_head(&mut server)?;
    let head = std::str::from_utf8(&head).map_err(|e| e.to_string())?;
    let _ = client
        .write_all(closing(head).as_bytes())
        .and_then(|()| client.write_all(&rest));
    let _ = std::io::copy(&mut server, client);
    Ok(())
}

/// Reply head `head` with its connection headers replaced by "connection: close".
fn closing(head: &str) -> String {
    let mut lines: Vec<&str> = head.split("\r\n").filter(|l| !l.is_empty()).collect();
    lines.retain(|l| {
        let name = l
            .split(':')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        name != "connection" && name != "keep-alive"
    });
    format!("{}\r\nconnection: close\r\n\r\n", lines.join("\r\n"))
}

/// Reads up to and including the blank line that ends a head, giving the head and whatever came after it.
fn read_head(stream: &mut impl Read) -> Result<(Vec<u8>, Vec<u8>), String> {
    let mut read = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        if let Some(end) = read.windows(4).position(|w| w == b"\r\n\r\n") {
            let rest = read.split_off(end + 4);
            return Ok((read, rest));
        }
        if read.len() > MAX_HEAD {
            return Err("The head is too long.".into());
        }
        let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("The connection closed before the head ended.".into());
        }
        read.extend_from_slice(&buf[..n]);
    }
}

/// Reads one request from `stream`, its body whole whether sent with a length or in chunks.
pub(super) fn read_request(stream: &mut impl Read) -> Result<Request, String> {
    let (head, rest) = read_head(stream)?;
    let head = String::from_utf8(head).map_err(|e| e.to_string())?;
    let mut lines = head.split("\r\n").filter(|l| !l.is_empty());
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(target)) = (first.next(), first.next()) else {
        return Err("No request line.".into());
    };
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_string(), v.trim().to_string()))
        .collect();
    let header = |name: &str| {
        headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    };
    let mut body_reader = BufReader::new(Cursor::new(rest).chain(stream));
    let body = if header("transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked")) {
        read_chunked(&mut body_reader)?
    } else {
        let length: usize = header("content-length")
            .unwrap_or("0")
            .parse()
            .map_err(|_| "Bad content-length.".to_string())?;
        let mut body = vec![0; length];
        body_reader
            .read_exact(&mut body)
            .map_err(|e| e.to_string())?;
        body
    };
    Ok(Request {
        method: method.into(),
        target: target.into(),
        headers,
        body,
    })
}

/// A chunked body, decoded.
fn read_chunked(reader: &mut impl BufRead) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).map_err(|e| e.to_string())?;
        let size = line.trim().split(';').next().unwrap_or_default();
        let size = usize::from_str_radix(size, 16).map_err(|_| "Bad chunk size.".to_string())?;
        let mut chunk = vec![0; size + 2];
        reader.read_exact(&mut chunk).map_err(|e| e.to_string())?;
        if size == 0 {
            return Ok(body);
        }
        body.extend_from_slice(&chunk[..size]);
    }
}

/// A short plain-text reply that closes the connection.
pub(super) fn plain_reply(code: u16, reason: &str, body: &str) -> Vec<u8> {
    format!("HTTP/1.1 {code} {reason}\r\ncontent-type: text/plain\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len())
        .into_bytes()
}
