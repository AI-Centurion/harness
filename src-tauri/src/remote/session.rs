//! One browser's tunnel, from its handshake until it closes: who it is, then each request it sends.
//!
//! The browser's first frame is the Noise handshake's first message, carrying a `Hello`. This Mac answers with
//! `{"access"}` when the browser gets in, `{"asking":true,"message"}` while the owner is asked about the device, or
//! `{"refused"}`, and then drops it unless it got in. After that each stream is one request (`call`, `attach`, `get`, `ping`),
//! or a terminal, which stays open until either side ends it.

use std::collections::HashMap;

use serde_json::json;

use super::*;

mod requests;
pub(super) use requests::{answered, failed};
use requests::start;

/// Who a tunnel is for, and what they may do.
#[derive(Debug, Clone)]
pub(super) struct Who {
    pub(super) access: Access,
    pub(super) peer: Peer,
}

/// One device's connection on the relay, as the link hands it over.
pub(super) struct Device {
    pub(super) id: DeviceId,
    pub(super) inbound: mpsc::UnboundedReceiver<Vec<u8>>,
    pub(super) link: mpsc::Sender<Out>,
}

/// A message for the browser, on a stream.
pub(super) struct Reply {
    pub(super) stream: u32,
    pub(super) msg: Msg,
    /// Whether the stream ends with it.
    pub(super) end: bool,
}

pub(super) async fn run(app: AppHandle, mut device: Device) {
    if let Some((who, cipher)) = handshake(&app, &mut device).await {
        serve(&app, &mut device, who, cipher).await;
    }
    let _ = device.link.send(Out::Close(device.id)).await;
}

async fn handshake(app: &AppHandle, device: &mut Device) -> Option<(Who, Cipher)> {
    let first = device.inbound.recv().await?;
    let keys = keys(app).ok()?;
    let (responder, payload, key) = Responder::read(&keys.noise_private, &first).ok()?;
    let hello: access::Hello = serde_json::from_slice(&payload).unwrap_or_default();
    let (answer, who) = admit(app, &b64url(&key), &hello).await;
    let (msg2, cipher) = responder.answer(answer.to_string().as_bytes()).ok()?;
    device.link.send(Out::Frame(device.id, msg2)).await.ok()?;
    Some((who?, cipher))
}

/// The handshake's answer, and who the tunnel is for when they get in.
async fn admit(app: &AppHandle, key: &str, hello: &access::Hello) -> (serde_json::Value, Option<Who>) {
    let db = app.state::<Db>();
    let sharing = with_db(&db, switches::read).map(|s| s.sharing).unwrap_or(false);
    let admitted = match with_db(&db, |c| access::admit(c, key, hello, code_hash)) {
        Ok(a) => a,
        Err(e) => return (json!({ "refused": e }), None),
    };
    if admitted.asked {
        let body = format!("{} wants to read your Harness. Allow or refuse it in Harness.", admitted.peer.name);
        crate::notify::send(app, "A new device wants read access", &body, json!({}));
    }
    match unshared(admitted.decision, sharing) {
        Decision::Grant(_) if !setup_done(app).await => (json!({ "refused": SETTING_UP }), None),
        Decision::Grant(access) => (json!({ "access": access }), Some(Who { access, peer: admitted.peer })),
        Decision::Ask => (json!({ "asking": true, "message": ASKING }), None),
        Decision::Refuse => (json!({ "refused": REFUSED }), None),
    }
}

pub(super) const ASKING: &str =
    "Harness on the Mac is asking whether this device may read. Once it is allowed there, open this page again.";
pub(super) const REFUSED: &str = "This Harness has not let this browser in. Ask its owner for a new pairing code or invite link.";

/// Answers the tunnel's requests until it closes, the link drops it, or every tunnel is cut off.
async fn serve(app: &AppHandle, device: &mut Device, who: Who, mut cipher: Cipher) {
    let (replies, mut outbox) = mpsc::unbounded_channel::<Reply>();
    let mut assembler = Assembler::default();
    let mut terminals: HashMap<u32, mpsc::UnboundedSender<Msg>> = HashMap::new();
    let mut epoch = app.state::<Remote>().epoch.subscribe();
    loop {
        tokio::select! {
            frame = device.inbound.recv() => {
                let Some(plain) = frame.and_then(|f| cipher.open(&f)) else { return };
                match assembler.take(&plain) {
                    Ok(Arrived::Part) => {}
                    Ok(Arrived::End(stream)) => drop(terminals.remove(&stream)),
                    Ok(Arrived::Message { stream, msg, end }) => {
                        if let Some(input) = terminals.get(&stream) {
                            let _ = input.send(msg);
                        } else if let Some(input) = start(app, &who, stream, msg, replies.clone()) {
                            terminals.insert(stream, input);
                        }
                        if end {
                            terminals.remove(&stream);
                        }
                    }
                    Err(_) => return,
                }
            }
            Some(reply) = outbox.recv() => {
                for plain in frames(reply.stream, &reply.msg, reply.end) {
                    let Ok(sealed) = cipher.seal(&plain) else { return };
                    if device.link.send(Out::Frame(device.id, sealed)).await.is_err() {
                        return;
                    }
                }
                if reply.end {
                    terminals.remove(&reply.stream);
                }
            }
            _ = epoch.changed() => return,
        }
    }
}
