//! Runs one `str0m` peer on its UDP socket: datagrams in and out, its timers, and the data channel's messages to and
//! from the session. It ends, dropping its channels, when the channel or ICE closes, when the session lets go, or
//! when no channel opened within `CONNECT_WITHIN`.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use str0m::channel::ChannelId;
use str0m::net::{Protocol, Receive};
use str0m::{Event, IceConnectionState, Input, Output, Rtc};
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

pub(super) async fn run(rtc: Rtc, socket: UdpSocket, local: SocketAddr, ends: Ends) {
    let Ends { to_session, mut from_session, open } = ends;
    let mut peer = Peer { rtc, channel: None, pending: VecDeque::new(), open: Some(open), to_session };
    let give_up = Instant::now() + CONNECT_WITHIN;
    let mut buf = vec![0u8; 2048];
    loop {
        let Some(wake) = peer.drain(&socket).await else { return };
        if peer.channel.is_none() && Instant::now() >= give_up {
            return;
        }
        let input = tokio::select! {
            got = socket.recv_from(&mut buf) => {
                let Ok((n, source)) = got else { return };
                let Ok(contents) = buf[..n].try_into() else { continue };
                Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: local, contents })
            }
            frame = from_session.recv() => {
                let Some(frame) = frame else { return };
                peer.pending.push_back(frame);
                if !peer.flush() {
                    return;
                }
                continue;
            }
            _ = tokio::time::sleep_until(wake.min(give_up).into()) => Input::Timeout(Instant::now()),
        };
        if peer.rtc.handle_input(input).is_err() {
            return;
        }
    }
}

impl Peer {
    /// Sends what the peer has to send and acts on its events. Gives when it next needs a timeout; None once it ends.
    async fn drain(&mut self, socket: &UdpSocket) -> Option<Instant> {
        loop {
            match self.rtc.poll_output().ok()? {
                Output::Timeout(at) => return Some(at),
                Output::Transmit(t) => drop(socket.send_to(&t.contents, t.destination).await),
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
