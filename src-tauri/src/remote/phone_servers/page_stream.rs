//! One stream to a server's page. This Mac sends at most `WINDOW` bytes past what the page says it has taken, so a page
//! that reads slowly, or a slow relay, does not fill this Mac's memory.

use serde_json::{json, Value};
use tokio::sync::Semaphore;

use super::*;

const WINDOW: usize = 1024 * 1024;
/// One frame's worth, so other streams' frames get in between.
const PART: usize = 32 * 1024;

#[derive(Clone)]
pub(super) struct PageStream {
    stream: u32,
    replies: mpsc::UnboundedSender<Reply>,
    may_send: Arc<Semaphore>,
}

impl PageStream {
    pub(super) fn new(stream: u32, replies: mpsc::UnboundedSender<Reply>) -> Self {
        PageStream { stream, replies, may_send: Arc::new(Semaphore::new(WINDOW)) }
    }

    pub(super) fn say(&self, header: Value) {
        self.reply(Msg::new(header, []), false);
    }

    /// The stream's last message.
    pub(super) fn end(&self, header: Value) {
        self.reply(Msg::new(header, []), true);
    }

    pub(super) fn fail(&self, why: &str) {
        self.end(json!({ "error": why }));
    }

    /// Sends `bytes` in parts, each once the page has taken enough of those before.
    pub(super) async fn send_parts(&self, bytes: &[u8]) {
        for part in bytes.chunks(PART) {
            self.send(json!({}), part).await;
        }
    }

    /// Sends one message whole, once the page has taken enough of those before.
    pub(super) async fn send(&self, header: Value, body: &[u8]) {
        let Ok(allowed) = self.may_send.acquire_many(body.len().min(WINDOW) as u32).await else { return };
        allowed.forget();
        self.reply(Msg::new(header, body), false);
    }

    /// The page has taken `bytes` more. Never lets more than a window be on its way.
    pub(super) fn taken(&self, bytes: u64) {
        let room = WINDOW.saturating_sub(self.may_send.available_permits());
        self.may_send.add_permits(room.min(bytes.try_into().unwrap_or(usize::MAX)));
    }

    fn reply(&self, msg: Msg, end: bool) {
        let _ = self.replies.send(Reply { stream: self.stream, msg, end });
    }
}
