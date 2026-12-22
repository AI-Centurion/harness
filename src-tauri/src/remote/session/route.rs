//! Which way a tunnel's frames go: through the relay, until a direct channel (rtc.rs) opens. Each side moves on its
//! own: once its end of the channel is open it sends `{"op":"moved"}` on stream 0 through the relay, the last frame it
//! sends there, and sends every later frame on the channel. The other side reads the channel only after it reads that
//! frame from the relay, so frames keep their order across the move. A channel that fails before either side moved is
//! dropped, and the tunnel stays on the relay; once either side moved, it ends the tunnel, and the page opens a new one.

use tokio::sync::{mpsc, oneshot};

use super::super::rtc::Direct;

/// The stream of the tunnel's own messages; the page numbers its streams from 1.
pub(in crate::remote) const CONTROL: u32 = 0;
pub(in crate::remote) const MOVED: &str = "moved";

#[derive(Default)]
pub(super) struct Route {
    pub(super) inbound: Option<mpsc::UnboundedReceiver<Vec<u8>>>,
    pub(super) outbound: Option<mpsc::UnboundedSender<Vec<u8>>>,
    pub(super) open: Option<oneshot::Receiver<()>>,
    /// Being set up: an offer is being answered.
    pub(super) answering: bool,
    /// The page moved: its frames come on the channel.
    pub(super) reading: bool,
    /// This Mac moved: its frames go on the channel.
    pub(super) sending: bool,
}

impl Route {
    /// Whether a new offer can be answered: one channel a tunnel, set up once.
    pub(super) fn free(&self) -> bool {
        !self.answering && self.outbound.is_none()
    }

    /// An offer is being answered.
    pub(super) fn answering(&mut self) {
        self.answering = true;
    }

    /// The offer being answered came to nothing.
    pub(super) fn unanswered(&mut self) {
        self.answering = false;
    }

    pub(super) fn set(&mut self, direct: Direct) {
        self.answering = false;
        self.inbound = Some(direct.inbound);
        self.outbound = Some(direct.outbound);
        self.open = Some(direct.open);
    }

    /// Whether the tunnel lives on after the channel closed: only if neither side moved to it.
    pub(super) fn lost(&mut self) -> bool {
        let survives = !self.reading && !self.sending;
        *self = Route::default();
        survives
    }

    /// The page says it moved. False when there is no channel for it to have moved to.
    pub(super) fn page_moved(&mut self) -> bool {
        self.reading = self.inbound.is_some();
        self.reading
    }

    /// This Mac's end opened and it told the page so: from now on its frames go on the channel.
    pub(super) fn mac_moved(&mut self) {
        self.sending = true;
    }

    /// Sends a sealed frame on the channel; false when it is gone. Only once this Mac moved.
    pub(super) fn send_direct(&self, sealed: Vec<u8>) -> bool {
        self.outbound
            .as_ref()
            .is_some_and(|o| o.send(sealed).is_ok())
    }
}

/// The next frame on the channel once the page moved; never before. None when the channel closed.
pub(super) async fn next_direct(
    inbound: &mut Option<mpsc::UnboundedReceiver<Vec<u8>>>,
    reading: bool,
) -> Option<Vec<u8>> {
    match inbound {
        Some(rx) if reading => rx.recv().await,
        _ => std::future::pending().await,
    }
}

/// Whether the channel opened, once that is settled; never while there is no channel being set up.
pub(super) async fn opened(open: &mut Option<oneshot::Receiver<()>>) -> bool {
    let Some(rx) = open else {
        return std::future::pending().await;
    };
    let ok = rx.await.is_ok();
    *open = None;
    ok
}

#[cfg(test)]
mod tests;
