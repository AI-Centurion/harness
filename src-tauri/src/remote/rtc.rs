//! A WebRTC data channel straight between a phone and this Mac, so a tunnel's frames stop going through the relay.
//! The page sends its offer through the tunnel (session.rs); this Mac answers with a `str0m` peer on a UDP socket of
//! its own on each network interface, offering those addresses and the public ones a STUN server sees. The frames on the
//! channel are the tunnel's own, still sealed by Noise; the DTLS fingerprints came through the tunnel, so no one else
//! can sit in the middle.

use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

use futures_util::future::join_all;
use str0m::change::SdpOffer;
use str0m::{Candidate, RtcConfig};
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, oneshot};

mod driver;
mod interfaces;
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

/// The offer without its private addresses: a GitHub runner's are on a network this Mac is not on, and an offer may not
/// have this Mac try addresses on the owner's own network.
pub(super) fn public_only(offer: &str) -> String {
    let public = |line: &str| match line.strip_prefix("a=candidate:") {
        Some(candidate) => candidate.split(' ').nth(4).and_then(|a| a.parse().ok()).is_some_and(interfaces::is_public),
        None => true,
    };
    offer.split_inclusive("\r\n").filter(|line| public(line)).collect()
}

/// `answer`, asking `stun` for this Mac's public address; with none, offering only its local ones.
async fn answer_via(offer: &str, stun: Option<&str>) -> Result<(String, Direct), String> {
    let offer = SdpOffer::from_sdp_string(offer).map_err(|e| e.to_string())?;
    let sockets = bind(interfaces::addresses()).await;
    if sockets.is_empty() {
        return Err("This Mac has no network address.".into());
    }
    let mut rtc = RtcConfig::new().set_sctp_max_buffered_amount(BUFFERED).build(Instant::now());
    for (_, local) in &sockets {
        rtc.add_local_candidate(Candidate::host(*local, "udp").map_err(|e| e.to_string())?);
    }
    for c in public_candidates(&sockets, stun).await {
        rtc.add_local_candidate(c);
    }
    let answer = rtc.sdp_api().accept_offer(offer).map_err(|e| e.to_string())?;
    let (to_session, inbound) = mpsc::unbounded_channel();
    let (outbound, from_session) = mpsc::unbounded_channel();
    let (open_tx, open) = oneshot::channel();
    let ends = driver::Ends { to_session, from_session, open: open_tx };
    tauri::async_runtime::spawn(driver::run(rtc, sockets, ends));
    Ok((answer.to_sdp_string(), Direct { inbound, outbound, open }))
}

/// A UDP socket on each of `ips`, with the address it is bound to; an address that will not bind is left out.
async fn bind(ips: Vec<IpAddr>) -> Vec<(UdpSocket, SocketAddr)> {
    let mut sockets = Vec::new();
    for ip in ips {
        let Ok(socket) = UdpSocket::bind((ip, 0)).await else { continue };
        if let Ok(local) = socket.local_addr() {
            sockets.push((socket, local));
        }
    }
    sockets
}

/// The address the STUN server sees each socket's datagrams come from, where that is not the socket's own address.
async fn public_candidates(sockets: &[(UdpSocket, SocketAddr)], stun: Option<&str>) -> Vec<Candidate> {
    let Some(server) = stun else { return Vec::new() };
    let seen = join_all(sockets.iter().map(|(socket, _)| stun::public_address(socket, server))).await;
    let mut candidates = Vec::new();
    let mut offered = Vec::new();
    for ((_, local), public) in sockets.iter().zip(seen) {
        let Some(public) = public.filter(|p| p != local && !offered.contains(p)) else { continue };
        if let Ok(c) = Candidate::server_reflexive(public, *local, "udp") {
            offered.push(public);
            candidates.push(c);
        }
    }
    candidates
}
