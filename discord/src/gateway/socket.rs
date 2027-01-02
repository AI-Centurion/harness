//! The gateway's WebSocket: JSON in text frames, over TLS for `wss://` and plain for `ws://` (the tests' stand-in).
//! Reading waits a second at most, so the connection can send its heartbeats and notice the helper stopping.

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde_json::Value;
use tungstenite::protocol::frame::coding::CloseCode;
use tungstenite::{Error, Message, WebSocket};

trait Stream: Read + Write + Send {}
impl<T: Read + Write + Send> Stream for T {}

pub struct Socket(WebSocket<Box<dyn Stream>>);

/// Why the socket ended: the close code Discord gave, if any, or what failed.
#[derive(Debug, PartialEq)]
pub enum Ended {
    Closed(Option<u16>),
    Failed(String),
}

/// How long one read waits.
const READ_WAIT: Duration = Duration::from_secs(1);

impl Socket {
    pub fn connect(url: &str) -> Result<Socket, String> {
        let (secure, host, port) = parts(url).ok_or("The gateway's address is not valid.")?;
        let address = (host.as_str(), port).to_socket_addrs().map_err(unreachable)?.next().ok_or("The gateway has no address.")?;
        let tcp = TcpStream::connect_timeout(&address, Duration::from_secs(30)).map_err(unreachable)?;
        tcp.set_read_timeout(Some(Duration::from_secs(30))).map_err(unreachable)?;
        let timeouts = tcp.try_clone().map_err(unreachable)?;
        let stream: Box<dyn Stream> = if secure {
            let name = ServerName::try_from(host.clone()).map_err(|_| "The gateway's name is not valid.")?;
            let connection = ClientConnection::new(tls_config(), name).map_err(|e| e.to_string())?;
            Box::new(StreamOwned::new(connection, tcp))
        } else {
            Box::new(tcp)
        };
        let (socket, _) = tungstenite::client(url, stream).map_err(|e| format!("Could not reach Discord's gateway: {e}"))?;
        timeouts.set_read_timeout(Some(READ_WAIT)).map_err(unreachable)?;
        Ok(Socket(socket))
    }

    pub fn send(&mut self, payload: &Value) -> Result<(), Ended> {
        self.0.send(Message::text(payload.to_string())).map_err(ended)
    }

    /// The next payload, or None when none came within a second.
    pub fn read(&mut self) -> Result<Option<Value>, Ended> {
        loop {
            match self.0.read() {
                Ok(Message::Text(text)) => return Ok(serde_json::from_str(text.as_str()).ok()),
                Ok(Message::Close(frame)) => return Err(Ended::Closed(frame.map(|f| u16::from(f.code)))),
                Ok(_) => continue,
                Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Ok(None),
                Err(e) => return Err(ended(e)),
            }
        }
    }

    /// Closes the socket with `code`: 1000 ends the session, another code keeps it for resuming.
    pub fn close(mut self, code: u16) {
        let frame = tungstenite::protocol::CloseFrame { code: CloseCode::from(code), reason: "".into() };
        let _ = self.0.close(Some(frame));
        let _ = self.0.flush();
    }
}

fn ended(e: Error) -> Ended {
    match e {
        Error::ConnectionClosed | Error::AlreadyClosed => Ended::Closed(None),
        other => Ended::Failed(format!("The Discord gateway connection failed: {other}")),
    }
}

fn unreachable(e: std::io::Error) -> String {
    format!("Could not reach Discord's gateway: {e}")
}

/// Whether `url` is secure, its host and its port.
fn parts(url: &str) -> Option<(bool, String, u16)> {
    let (secure, rest) = match url.split_once("://")? {
        ("wss", rest) => (true, rest),
        ("ws", rest) => (false, rest),
        _ => return None,
    };
    let authority = rest.split(['/', '?']).next()?;
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (authority, if secure { 443 } else { 80 }),
    };
    (!host.is_empty()).then(|| (secure, host.to_string(), port))
}

fn tls_config() -> Arc<ClientConfig> {
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    // ring, as in rest.rs; rustls marks it deprecated only because it lacks post-quantum key exchange.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().expect("ring supports TLS 1.2 and 1.3");
    Arc::new(config.with_root_certificates(roots).with_no_client_auth())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_host_and_port_of_a_gateway_address() {
        assert_eq!(parts("wss://gateway.discord.gg/?v=9&encoding=json"), Some((true, "gateway.discord.gg".into(), 443)));
        assert_eq!(parts("ws://127.0.0.1:4100/?v=9"), Some((false, "127.0.0.1".into(), 4100)));
        assert_eq!(parts("https://gateway.discord.gg"), None);
    }
}
