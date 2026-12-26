//! Where a listed server is, and a connection to it.

use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;

use super::*;

pub(super) trait Connection: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Connection for T {}

/// A server's own address, as its pages would see it when opened on the machine it runs on.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Address {
    pub(super) https: bool,
    pub(super) host: String,
    pub(super) port: u16,
    /// The run whose runner it is on; None for a server on this Mac.
    pub(super) run_id: Option<String>,
}

impl Address {
    /// None for a server on this Mac whose address is not on this Mac.
    pub(super) fn of(server: &Server) -> Option<Self> {
        if let (Some(run_id), Some(address)) = (&server.run_id, &server.runner_address) {
            return Some(Address { https: address.starts_with("https:"), host: "localhost".into(), port: port_of(address)?, run_id: Some(run_id.clone()) });
        }
        let url = tauri::Url::parse(&server.url).ok()?;
        let host = url.host_str()?.to_string();
        // An address every interface answers at is reached on loopback.
        let host = if host == "0.0.0.0" { "localhost".into() } else { host };
        let local = host == "localhost" || host.ends_with(".localhost") || host == "127.0.0.1" || host == "[::1]";
        local.then(|| Address { https: url.scheme() == "https", port: url.port_or_known_default().unwrap_or(80), host, run_id: None })
    }

    /// `<host>:<port>`, without the port where a browser would leave it out.
    pub(super) fn authority(&self) -> String {
        let usual = if self.https { 443 } else { 80 };
        if self.port == usual { self.host.clone() } else { format!("{}:{}", self.host, self.port) }
    }

    pub(super) fn origin(&self) -> String {
        format!("{}://{}", if self.https { "https" } else { "http" }, self.authority())
    }

    pub(super) async fn connect(&self, app: &AppHandle) -> Result<Box<dyn Connection>, String> {
        if let Some(run_id) = &self.run_id {
            // The runner makes the TLS connection to a server that wants one.
            return Ok(Box::new(app.state::<Remote>().runners.connect(run_id, self.port).await?));
        }
        let loopback = if self.host == "[::1]" { "::1" } else if self.host == "127.0.0.1" { "127.0.0.1" } else { "localhost" };
        let socket = TcpStream::connect((loopback, self.port)).await.map_err(|e| e.to_string())?;
        let _ = socket.set_nodelay(true);
        if !self.https {
            return Ok(Box::new(socket));
        }
        // On this Mac, so a development certificate is fine.
        let tls = tokio_native_tls::native_tls::TlsConnector::builder().danger_accept_invalid_certs(true).danger_accept_invalid_hostnames(true).build().map_err(|e| e.to_string())?;
        Ok(Box::new(tokio_native_tls::TlsConnector::from(tls).connect(&self.host, socket).await.map_err(|e| e.to_string())?))
    }
}
