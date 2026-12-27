//! Runs one `str0m` peer on its UDP sockets, one per local address: datagrams in and out, its timers, and the data channel's messages to and
//! from the session. It ends, dropping its channels, when the channel or ICE closes, when the session lets go, or
//! when no channel opened within `CONNECT_WITHIN`.

use std::collections::VecDeque;
use std::future::poll_fn;
use std::io;
use std::net::SocketAddr;
use std::task::Poll;
use std::time::{Duration, Instant};

use str0m::channel::ChannelId;
use str0m::net::{Protocol, Receive};
use str0m::{Event, IceConnectionState, Input, Output, Rtc};
use tokio::io::ReadBuf;
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, oneshot};

const CONNECT_WITHIN: Duration = Duration::from_secs(20);
/// Below this many bytes waiting to go, the channel takes more of `pending`.
const LOW_WATER: usize = 256 * 1024;

pub(super) struct Ends {
    /// Each data channel message the page sends.
    pub(super) to_session: mpsc::UnboundedSender<Vec<u8>>,
    /// What the session sends the page.
    pub(super) from_session: mpsc::UnboundedReceiver<Vec<u8>>,
    /// Fired once the data channel is open.
    pub(super) open: oneshot::Sender<()>,
}

struct Peer {
    rtc: Rtc,
    channel: Option<ChannelId>,
    /// Messages the channel had no room for yet, in order.
    pending: VecDeque<Vec<u8>>,
    open: Option<oneshot::Sender<()>>,
    to_session: mpsc::UnboundedSender<Vec<u8>>,
}

/// Each socket, with the address it is bound to.
type Sockets = [(UdpSocket, SocketAddr)];

pub(super) async fn run(rtc: Rtc, sockets: Vec<(UdpSocket, SocketAddr)>, ends: Ends) {
    let Ends { to_session, mut from_session, open } = ends;
    let mut peer = Peer { rtc, channel: None, pending: VecDeque::new(), open: Some(open), to_session };
    let give_up = Instant::now() + CONNECT_WITHIN;
    let mut buf = vec![0u8; 2048];
    loop {
        let Some(wake) = peer.drain(&sockets).await else { return };
        if peer.channel.is_none() && Instant::now() >= give_up {
            return;
        }
        let input = tokio::select! {
            got = recv(&sockets, &mut buf) => {
                let Ok((n, source, destination)) = got else { return };
                let Ok(contents) = buf[..n].try_into() else { continue };
                Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination, contents })
            }
            frame = from_session.recv() => {
                let Some(frame) = frame else { return };
                peer.pending.push_back(frame);
                if !peer.flush() {
                    return;
                }
                continue;
            }
            _ = tokio::time::sleep_until(sleeps_until(wake, give_up, peer.channel.is_some()).into()) => Input::Timeout(Instant::now()),
        };
        if peer.rtc.handle_input(input).is_err() {
            return;
        }
    }
}

/// When the loop goes on by itself: at the peer's own timeout, or at `give_up` while no channel has `opened`.
pub(super) fn sleeps_until(wake: Instant, give_up: Instant, opened: bool) -> Instant {
    if opened { wake } else { wake.min(give_up) }
}

/// The next datagram on any of `sockets`: its length in `buf`, who sent it, and the address it came to.
async fn recv(sockets: &Sockets, buf: &mut [u8]) -> io::Result<(usize, SocketAddr, SocketAddr)> {
    poll_fn(|cx| {
        for (socket, local) in sockets {
            let mut read = ReadBuf::new(buf);
            if let Poll::Ready(got) = socket.poll_recv_from(cx, &mut read) {
                return Poll::Ready(got.map(|source| (read.filled().len(), source, *local)));
            }
        }
        Poll::Pending
    })
    .await
}

impl Peer {
    /// Sends what the peer has to send and acts on its events. Gives when it next needs a timeout; None once it ends.
    async fn drain(&mut self, sockets: &Sockets) -> Option<Instant> {
        loop {
            match self.rtc.poll_output().ok()? {
                Output::Timeout(at) => return Some(at),
                Output::Transmit(t) => {
                    if let Some((socket, _)) = sockets.iter().find(|(_, local)| *local == t.source) {
                        let _ = socket.send_to(&t.contents, t.destination).await;
                    }
                }
                Output::Event(event) => self.on(event)?,
            }
        }
    }

    fn on(&mut self, event: Event) -> Option<()> {
        match event {
            Event::ChannelOpen(id, _) => {
                self.channel = Some(id);
                self.rtc.channel(id)?.set_buffered_amount_low_threshold(LOW_WATER);
                let _ = self.open.take()?.send(());
                self.flush().then_some(())
            }
            Event::ChannelData(data) => self.to_session.send(data.data).ok(),
            Event::ChannelBufferedAmountLow(_) => self.flush().then_some(()),
            Event::ChannelClose(_) | Event::IceConnectionStateChange(IceConnectionState::Disconnected) => None,
            _ => Some(()),
        }
    }

    /// Writes as much of `pending` as the channel takes. False when the channel failed.
    fn flush(&mut self) -> bool {
        let Some(id) = self.channel else { return true };
        let Some(mut channel) = self.rtc.channel(id) else { return false };
        while let Some(frame) = self.pending.front() {
            match channel.write(true, frame) {
                Ok(true) => drop(self.pending.pop_front()),
                Ok(false) => return true,
                Err(_) => return false,
            }
        }
        true
    }
}
