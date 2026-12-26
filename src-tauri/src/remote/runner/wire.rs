//! Seals and opens the frames of one runner's tunnel, and sends them on the direct link while there is one, else
//! through the relay (two_paths.rs).

use serde_json::json;
use tokio::sync::oneshot;

use super::super::rtc::{self, Direct};
use super::two_paths::{Arriving, Unconfirmed};
use super::*;

/// The stream of the tunnel's own messages, and that of the task's files. This Mac opens the others (connections.rs).
pub(super) const CONTROL: u32 = 0;
pub(super) const FILES: u32 = 1;
/// How many frames may come over the direct link before the runner is told they arrived.
const CONFIRM_EVERY: u32 = 64;

/// What happens on the direct link, or on the way to one.
pub(super) enum DirectEvent {
    Frame(Vec<u8>),
    Lost,
    /// The answer to the runner's offer, to be sent to it.
    Answered(String),
}

type Answering = oneshot::Receiver<Result<(String, Direct), String>>;

pub(super) struct Wire {
    device: DeviceId,
    link: mpsc::Sender<Out>,
    cipher: Cipher,
    assembler: Assembler,
    arriving: Arriving,
    unconfirmed: Unconfirmed,
    answering: Option<Answering>,
    direct: Option<Direct>,
    /// The direct link's channel is open, so frames go over it.
    direct_open: bool,
    /// How many frames came over the direct link since the runner was last told.
    to_confirm: u32,
}

impl Wire {
    pub(super) fn new(device: DeviceId, link: mpsc::Sender<Out>, cipher: Cipher) -> Self {
        Wire {
            device,
            link,
            cipher,
            assembler: Assembler::default(),
            arriving: Arriving::default(),
            unconfirmed: Unconfirmed::default(),
            answering: None,
            direct: None,
            direct_open: false,
            to_confirm: 0,
        }
    }

    /// Sends `msg` on `stream`. False once the tunnel is closed.
    pub(super) async fn send(&mut self, stream: u32, msg: &Msg, end: bool) -> bool {
        self.send_plain(frames(stream, msg, end)).await
    }

    /// Closes `stream` with no message.
    pub(super) async fn end(&mut self, stream: u32) -> bool {
        let mut plain = stream.to_be_bytes().to_vec();
        plain.push(LAST | END);
        self.send_plain(vec![plain]).await
    }

    async fn send_plain(&mut self, plain: Vec<Vec<u8>>) -> bool {
        for plain in plain {
            let Ok(sealed) = self.cipher.seal(&plain) else { return false };
            if !self.transmit(sealed).await {
                return false;
            }
        }
        true
    }

    async fn transmit(&mut self, sealed: Vec<u8>) -> bool {
        let Some(direct) = self.direct.as_ref().filter(|_| self.direct_open) else { return self.relay(sealed).await };
        let sent = direct.outbound.send(sealed.clone()).is_ok();
        self.unconfirmed.add(sealed);
        sent || Box::pin(self.lose_direct(true)).await
    }

    async fn relay(&self, sealed: Vec<u8>) -> bool {
        self.link.send(Out::Frame(self.device, sealed)).await.is_ok()
    }

    /// The messages that can be read now that `frame` came, in order. None for one that is not the runner's.
    pub(super) fn open(&mut self, frame: Vec<u8>, over_direct: bool) -> Option<Vec<Arrived>> {
        let mut messages = Vec::new();
        for frame in self.arriving.take(frame)? {
            let arrived = self.assembler.take(&self.cipher.open(&frame)?).ok()?;
            let confirms = matches!(&arrived, Arrived::Message { stream: CONTROL, msg, .. } if msg.header["op"] == "received");
            self.to_confirm += u32::from(over_direct && !confirms);
            messages.push(arrived);
        }
        Some(messages)
    }

    /// Whether so much came over the direct link that the runner should be told now.
    pub(super) fn confirms_soon(&self) -> bool {
        self.to_confirm >= CONFIRM_EVERY
    }

    /// Tells the runner which frames arrived, if any came over the direct link since it was last told.
    pub(super) async fn confirm(&mut self) -> bool {
        if std::mem::take(&mut self.to_confirm) == 0 {
            return true;
        }
        self.send(CONTROL, &Msg::new(json!({ "op": "received", "upTo": self.arriving.next }), []), false).await
    }

    /// The runner has every frame before number `up_to`.
    pub(super) fn confirmed(&mut self, up_to: u64) {
        self.unconfirmed.confirmed(up_to);
    }

    /// Starts answering the runner's offer of a direct link; `direct_event` gives the answer.
    pub(super) async fn answer(&mut self, offer: &str) -> bool {
        let (tell, answering) = oneshot::channel();
        let offer = rtc::public_only(offer);
        tokio::spawn(async move { tell.send(rtc::answer(&offer).await) });
        self.answering = Some(answering);
        self.lose_direct(false).await
    }

    pub(super) async fn send_answer(&mut self, sdp: &str) -> bool {
        self.send(CONTROL, &Msg::new(json!({ "op": "rtc answer", "sdp": sdp }), []), false).await
    }

    /// Goes back to the relay, with every frame the direct link may have lost sent again; `tell` the runner when it may
    /// not know.
    pub(super) async fn lose_direct(&mut self, tell: bool) -> bool {
        self.direct = None;
        self.direct_open = false;
        for frame in self.unconfirmed.take_all() {
            if !self.relay(frame).await {
                return false;
            }
        }
        !tell || self.send(CONTROL, &Msg::new(json!({ "op": "direct lost" }), []), false).await
    }

    /// What happens next with the direct link. Waits for ever while there is none.
    pub(super) async fn direct_event(&mut self) -> DirectEvent {
        if let Some(answering) = &mut self.answering {
            let answered = answering.await;
            self.answering = None;
            // Without an answer the runner stays on the relay, and offers again later.
            if let Ok(Ok((sdp, direct))) = answered {
                self.direct = Some(direct);
                return DirectEvent::Answered(sdp);
            }
        }
        let Some(direct) = &mut self.direct else { return std::future::pending().await };
        if !self.direct_open {
            tokio::select! {
                biased;
                opened = &mut direct.open => match opened {
                    Ok(()) => self.direct_open = true,
                    Err(_) => return DirectEvent::Lost,
                },
                frame = direct.inbound.recv() => return frame.map_or(DirectEvent::Lost, DirectEvent::Frame),
            }
        }
        direct.inbound.recv().await.map_or(DirectEvent::Lost, DirectEvent::Frame)
    }
}
