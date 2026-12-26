//! One browser's tunnel, from its handshake until it closes: who it is, then each request it sends.
//!
//! The browser's first frame is the Noise handshake's first message, carrying a `Hello`. This Mac answers with
//! `{"access"}` when the browser gets in, `{"asking":true,"message"}` while the owner is asked about the device, or
//! `{"refused"}`, and then drops it unless it got in. After that each stream is one request (`call`, `attach`, `get`, `ping`),
//! or a terminal, which stays open until either side ends it, or `rtc`, the page's offer of a data channel straight to
//! this Mac (route.rs). The page a phone opened a server at has a tunnel of the same kind, with requests of its own
//! (phone_servers.rs).

use serde_json::json;

use super::phone_servers::OpenServer;
use super::*;

mod requests;
mod route;
mod serve;
pub(super) use requests::{answered, failed};
use requests::start;
use serve::serve;

/// Who a tunnel is for, and what they may do.
#[derive(Debug, Clone)]
pub(super) struct Who {
    pub(super) access: Access,
    pub(super) peer: Peer,
}

/// What a tunnel reaches.
#[derive(Debug, Clone)]
pub(super) enum Reach {
    /// Harness, as far as this access goes.
    Harness(Who),
    /// One server only, for the browser with key `browser` (phone_servers.rs).
    Server { opening: OpenServer, browser: String },
}

impl Reach {
    /// The key whose relayed bytes the tunnel's count for: a server opened on a phone counts for the phone.
    fn phone(&self) -> &str {
        match self {
            Reach::Harness(who) => &who.peer.key,
            Reach::Server { opening, .. } => &opening.phone,
        }
    }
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
    if let Some((reach, cipher)) = handshake(&app, &mut device).await {
        serve(&app, &mut device, reach, cipher).await;
    }
    let _ = device.link.send(Out::Close(device.id)).await;
}

async fn handshake(app: &AppHandle, device: &mut Device) -> Option<(Reach, Cipher)> {
    let first = device.inbound.recv().await?;
    let keys = keys(app).ok()?;
    let (responder, payload, key) = Responder::read(&keys.noise_private, &first).ok()?;
    let hello: access::Hello = serde_json::from_slice(&payload).unwrap_or_default();
    let key = b64url(&key);
    let (answer, reach) = match &hello.server {
        Some(ticket) => admit_to_server(app, &key, ticket).await,
        None => {
            let (answer, who) = admit(app, &key, &hello).await;
            (answer, who.map(Reach::Harness))
        }
    };
    let (msg2, cipher) = responder.answer(answer.to_string().as_bytes()).ok()?;
    device.link.send(Out::Frame(device.id, msg2)).await.ok()?;
    let reach = reach?;
    device.link.send(Out::Phone(device.id, reach.phone().into())).await.ok()?;
    Some((reach, cipher))
}

/// The handshake's answer to the page a phone opened a server at, and what its tunnel reaches when it gets in.
async fn admit_to_server(app: &AppHandle, key: &str, ticket: &str) -> (serde_json::Value, Option<Reach>) {
    if !setup_done(app).await {
        return (json!({ "refused": SETTING_UP }), None);
    }
    match phone_servers::admit(app, key, ticket) {
        Ok((answer, opening)) => (answer, Some(Reach::Server { opening, browser: key.into() })),
        Err(e) => (json!({ "refused": e }), None),
    }
}

/// The handshake's answer, and who the tunnel is for when they get in.
async fn admit(app: &AppHandle, key: &str, hello: &access::Hello) -> (serde_json::Value, Option<Who>) {
    let db = app.state::<Db>();
    let Ok(switches) = with_db(&db, switches::read) else { return (json!({ "refused": REFUSED }), None) };
    // With both switches off the link is up only for runners, so no browser gets in.
    if !switches.linked() {
        return (json!({ "refused": OFF }), None);
    }
    let admitted = match with_db(&db, |c| access::admit(c, key, hello, code_hash)) {
        Ok(a) => a,
        Err(e) => return (json!({ "refused": e }), None),
    };
    if admitted.asked {
        let body = format!("{} wants to read your Harness. Allow or refuse it in Harness.", admitted.peer.name);
        crate::notify::send(app, "A new device wants read access", &body, json!({}));
    }
    match unshared(admitted.decision, switches.sharing) {
        Decision::Grant(_) if !setup_done(app).await => (json!({ "refused": SETTING_UP }), None),
        Decision::Grant(access) => (json!({ "access": access }), Some(Who { access, peer: admitted.peer })),
        Decision::Ask => (json!({ "asking": true, "message": ASKING }), None),
        Decision::Refuse => (json!({ "refused": REFUSED }), None),
    }
}

pub(super) const ASKING: &str =
    "Harness on the Mac is asking whether this device may read. Once it is allowed there, open this page again.";
pub(super) const OFF: &str = "Phone access and sharing are off in Harness on the Mac.";
pub(super) const REFUSED: &str = "This Harness has not let this browser in. Ask its owner for a new pairing code or invite link.";
