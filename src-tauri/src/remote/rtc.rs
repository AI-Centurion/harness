//! A WebRTC data channel straight between a phone and this Mac, so a tunnel's frames stop going through the relay.
//! The page sends its offer through the tunnel (session.rs); this Mac answers with a `str0m` peer on a UDP socket of
//! its own, offering its address on the local network and the public address a STUN server sees. The frames on the
//! channel are the tunnel's own, still sealed by Noise; the DTLS fingerprints came through the tunnel, so no one else
//! can sit in the middle.

use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

use str0m::change::SdpOffer;
use str0m::{Candidate, RtcConfig};
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, oneshot};

mod driver;
mod stun;

#[cfg(test)]
mod tests;

/// What `send` writes waits in the channel's buffer up to this many bytes.
const BUFFERED: usize = 1024 * 1024;

/// The session's end of a data channel being set up.
pub(super) struct Direct {
    /// Each frame the page sends on the channel.
    pub(super) inbound: mpsc::UnboundedReceiver<Vec<u8>>,
    /// Frames for the page.
    pub(super) outbound: mpsc::UnboundedSender<Vec<u8>>,
    /// Resolves once the channel is open; fails if it never opens.
    pub(super) open: oneshot::Receiver<()>,
}

/// Answers the page's SDP offer: gives the answer to send back, and the channel, which opens later or never.
pub(super) async fn answer(offer: &str) -> Result<(String, Direct), String> {
    answer_via(offer, Some(stun::SERVER)).await
}

/// `answer`, asking `stun` for this Mac's public address; with none, offering only its local one.
async fn answer_via(offer: &str, stun: Option<&str>) -> Result<(String, Direct), String> {
    let offer = SdpOffer::from_sdp_string(offer).map_err(|e| e.to_string())?;
    let socket = UdpSocket::bind("0.0.0.0:0").await.map_err(|e| e.to_string())?;
    let port = socket.local_addr().map_err(|e| e.to_string())?.port();
    let host = SocketAddr::new(lan_ip().ok_or("This Mac has no network address.")?, port);
    let mut rtc = RtcConfig::new().set_sctp_max_buffered_amount(BUFFERED).build(Instant::now());
    rtc.add_local_candidate(Candidate::host(host, "udp").map_err(|e| e.to_string())?);
    let public = match stun {
        Some(server) => stun::public_address(&socket, server).await,
        None => None,
    };
    if let Some(public) = public.filter(|p| *p != host) {
        if let Ok(c) = Candidate::server_reflexive(public, host, "udp") {
            rtc.add_local_candidate(c);
        }
    }
    let answer = rtc.sdp_api().accept_offer(offer).map_err(|e| e.to_string())?;
    let (to_session, inbound) = mpsc::unbounded_channel();
    let (outbound, from_session) = mpsc::unbounded_channel();
    let (open_tx, open) = oneshot::channel();
    let ends = driver::Ends { to_session, from_session, open: open_tx };
    tauri::async_runtime::spawn(driver::run(rtc, socket, host, ends));
    Ok((answer.to_sdp_string(), Direct { inbound, outbound, open }))
}

/// This Mac's address on the network its default route is on. Connecting a UDP socket sends nothing.
fn lan_ip() -> Option<IpAddr> {
    let probe = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    probe.connect("192.0.2.1:9").ok()?;
    Some(probe.local_addr().ok()?.ip()).filter(|ip| !ip.is_unspecified())
}
