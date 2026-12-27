//! Answers a tunnel's requests, through the relay or straight on a data channel (route.rs), until the tunnel closes,
//! the link drops it, or every tunnel is cut off.

use std::collections::HashMap;

use serde_json::json;

use super::route::{next_direct, opened, Route, CONTROL, MOVED};
use super::*;

const GUESTS_RELAYED: &str = "Invited people reach this Mac through the relay only.";
const ONE_CHANNEL: &str = "This tunnel already has a data channel.";

/// An offer answered: the stream it came on, and the channel or why there is none.
type Answered = (u32, Result<(String, rtc::Direct), String>);

struct Tunnel<'a> {
    app: &'a AppHandle,
    device: &'a mut Device,
    reach: Reach,
    cipher: Cipher,
    assembler: Assembler,
    /// What the page sends next on each open terminal and follow session. The tunnel's end drops them, which ends both.
    open_streams: HashMap<u32, mpsc::UnboundedSender<Msg>>,
    replies: mpsc::UnboundedSender<Reply>,
    answers: mpsc::UnboundedSender<Answered>,
    route: Route,
}

pub(super) async fn serve(app: &AppHandle, device: &mut Device, reach: Reach, cipher: Cipher) {
    let (replies, mut outbox) = mpsc::unbounded_channel::<Reply>();
    let (answers, mut offers) = mpsc::unbounded_channel::<Answered>();
    let mut epoch = app.state::<Remote>().epoch.subscribe();
    let mut t = Tunnel { app, device, reach, cipher, assembler: Assembler::default(), open_streams: HashMap::new(), replies, answers, route: Route::default() };
    loop {
        let alive = tokio::select! {
            frame = t.device.inbound.recv() => t.arrived(frame),
            frame = next_direct(&mut t.route.inbound, t.route.reading) => match frame {
                Some(f) => t.arrived(Some(f)),
                None => t.route.lost(),
            },
            open = opened(&mut t.route.open) => if open { t.moved().await } else { t.route.lost() },
            Some((stream, result)) = offers.recv() => t.send_answer(stream, result),
            Some(reply) = outbox.recv() => t.reply(reply).await,
            _ = epoch.changed() => false,
        };
        if !alive {
            return;
        }
    }
}

impl Tunnel<'_> {
    /// Acts on a frame from the page; false when the tunnel should close.
    fn arrived(&mut self, frame: Option<Vec<u8>>) -> bool {
        let Some(plain) = frame.and_then(|f| self.cipher.open(&f)) else { return false };
        match self.assembler.take(&plain) {
            Ok(Arrived::Part) => true,
            Ok(Arrived::End(stream)) => {
                self.open_streams.remove(&stream);
                true
            }
            Ok(Arrived::Message { stream: CONTROL, msg, .. }) => msg.header["op"] != MOVED || self.route.page_moved(),
            Ok(Arrived::Message { stream, msg, end }) => {
                self.request(stream, msg);
                if end {
                    self.open_streams.remove(&stream);
                }
                true
            }
            Err(_) => false,
        }
    }

    fn request(&mut self, stream: u32, msg: Msg) {
        if let Some(input) = self.open_streams.get(&stream) {
            let _ = input.send(msg);
            return;
        }
        if msg.header["op"] == "rtc" {
            self.offer(stream, msg);
            return;
        }
        let replies = self.replies.clone();
        let input = match &self.reach {
            Reach::Harness(who) => start(self.app, who, stream, msg, replies),
            Reach::Server { opening, browser } => phone_servers::start(self.app, opening, browser, stream, msg, replies),
        };
        if let Some(input) = input {
            self.open_streams.insert(stream, input);
        }
    }

    /// The page's offer of a data channel. The owner's devices only: the channel tells each side the other's address.
    fn offer(&mut self, stream: u32, msg: Msg) {
        if let Some((status, why)) = self.refusal() {
            let _ = self.replies.send(Reply { stream, msg: failed(status, why), end: true });
            return;
        }
        self.route.answering();
        let sdp = msg.header["sdp"].as_str().unwrap_or_default().to_string();
        let answers = self.answers.clone();
        tauri::async_runtime::spawn(async move { drop(answers.send((stream, rtc::answer(&sdp).await))) });
    }

    /// Why an offer cannot be taken now, if it cannot.
    fn refusal(&self) -> Option<(StatusCode, &'static str)> {
        if matches!(&self.reach, Reach::Harness(who) if who.access == Access::Guest) {
            Some((StatusCode::FORBIDDEN, GUESTS_RELAYED))
        } else if !self.route.free() {
            Some((StatusCode::CONFLICT, ONE_CHANNEL))
        } else {
            None
        }
    }

    /// Replies to the page's offer with this Mac's answer, or with why there is none.
    fn send_answer(&mut self, stream: u32, result: Result<(String, rtc::Direct), String>) -> bool {
        let msg = match result {
            Ok((sdp, direct)) => {
                self.route.set(direct);
                answered(StatusCode::OK, json!({ "sdp": sdp }), [])
            }
            Err(e) => {
                self.route.unanswered();
                failed(StatusCode::BAD_GATEWAY, &e)
            }
        };
        let _ = self.replies.send(Reply { stream, msg, end: true });
        true
    }

    /// This Mac's end of the channel opened: the last frame through the relay says so, and the rest go on the channel.
    async fn moved(&mut self) -> bool {
        let moved = Msg::new(json!({ "op": MOVED }), []);
        let sent = self.send(CONTROL, &moved, false).await;
        self.route.mac_moved();
        sent
    }

    async fn reply(&mut self, reply: Reply) -> bool {
        if reply.end {
            self.open_streams.remove(&reply.stream);
        }
        self.send(reply.stream, &reply.msg, reply.end).await
    }

    async fn send(&mut self, stream: u32, msg: &Msg, end: bool) -> bool {
        for plain in frames(stream, msg, end) {
            let Ok(sealed) = self.cipher.seal(&plain) else { return false };
            let sent = if self.route.sending {
                self.route.send_direct(sealed)
            } else {
                self.device.link.send(Out::Frame(self.device.id, sealed)).await.is_ok()
            };
            if !sent {
                return false;
            }
        }
        true
    }
}
