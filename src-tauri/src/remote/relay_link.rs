//! This Mac's WebSocket to its room on the relay: it claims the room by signing the relay's challenge with the room's
//! key, starts a tunnel (session.rs) for each device that joins, and passes frames between them. It reconnects with
//! backoff while phone access or sharing is on, and connects again at once when the relay in use changes.

use std::collections::HashMap;

use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::{protocol::CloseFrame, Error as WsError, Message};

use super::*;

mod backoff;
use backoff::Backoff;

/// How the link to the relay is, as Settings and the Pair phone dialog show it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkState {
    #[default]
    Off,
    Connecting,
    Connected,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkStatus {
    pub state: LinkState,
    /// Why the last try failed.
    pub error: Option<String>,
    /// Seconds until the next try.
    pub retry_in: Option<u64>,
}

pub fn link_status(app: &AppHandle) -> LinkStatus {
    app.state::<Remote>().link.lock().map(|l| l.clone()).unwrap_or_default()
}

fn set_status(app: &AppHandle, status: LinkStatus) {
    if let Ok(mut link) = app.state::<Remote>().link.lock() {
        *link = status;
    }
}

/// The relay's id for one device's connection.
pub(super) type DeviceId = [u8; 8];

/// What a tunnel sends through the link.
pub(super) enum Out {
    Frame(DeviceId, Vec<u8>),
    /// Asks the relay to drop the device.
    Close(DeviceId),
    /// Tells the relay the phone key the device got in by, so it counts the device's bytes against that phone.
    Phone(DeviceId, String),
}

/// Asks the relay for its usage report (usage.rs).
const ASK_USAGE: &str = r#"{"usage":true}"#;

/// Keeps the link up while the switches say so, for as long as the app runs.
pub fn watch(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut changed = app.state::<Remote>().changed.subscribe();
        let mut moved = app.state::<Remote>().moved.subscribe();
        let mut backoff = Backoff::default();
        loop {
            if !linked(&app) {
                set_status(&app, LinkStatus::default());
                backoff = Backoff::default();
                wait_for(&mut changed).await;
                continue;
            }
            set_status(&app, LinkStatus { state: LinkState::Connecting, ..link_status(&app) });
            let error = tokio::select! {
                e = connect(&app, &mut backoff) => e,
                _ = until_off(&app, &mut changed) => continue,
                _ = wait_for(&mut moved) => {
                    backoff = Backoff::default();
                    continue;
                }
            };
            let wait = backoff.next();
            set_status(&app, LinkStatus { state: LinkState::Connecting, error: Some(error), retry_in: Some(wait.as_secs()) });
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = until_off(&app, &mut changed) => {}
                _ = wait_for(&mut moved) => backoff = Backoff::default(),
            }
        }
    });
}

fn linked(app: &AppHandle) -> bool {
    with_db(&app.state::<Db>(), switches::read).is_ok_and(|s| s.linked())
}

async fn wait_for(changed: &mut watch::Receiver<()>) {
    if changed.changed().await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// Returns once both switches are off.
async fn until_off(app: &AppHandle, changed: &mut watch::Receiver<()>) {
    loop {
        wait_for(changed).await;
        if !linked(app) {
            return;
        }
    }
}

/// The relay's address for WebSockets.
fn ws_origin(app: &AppHandle) -> String {
    let origin = relay_origin(app);
    match origin.split_once("://") {
        Some(("http", rest)) => format!("ws://{rest}"),
        Some((_, rest)) => format!("wss://{rest}"),
        None => format!("wss://{origin}"),
    }
}

/// One connection to the relay, until it fails. Gives why.
const RELAY_CLOSED: &str = "The relay closed the connection.";

async fn connect(app: &AppHandle, backoff: &mut Backoff) -> String {
    match link(app, backoff).await {
        Ok(()) => RELAY_CLOSED.into(),
        Err(e) => e,
    }
}

/// Each device in the room, by id: where its frames go, to its session.
type Devices = HashMap<DeviceId, mpsc::UnboundedSender<Vec<u8>>>;

/// Opens the room as its Mac, then carries frames between the relay and each device's session until the link drops.
async fn link(app: &AppHandle, backoff: &mut Backoff) -> Result<(), String> {
    let keys = keys(app)?;
    let url = format!("{}/r/{}/mac", ws_origin(app), keys.room);
    let (socket, _) = tokio_tungstenite::connect_async(url).await.map_err(|e| format!("Cannot reach the relay: {e}"))?;
    let (mut sink, mut stream) = socket.split();
    claim(&keys, &mut sink, &mut stream).await?;
    set_status(app, LinkStatus { state: LinkState::Connected, ..Default::default() });
    *backoff = Backoff::default();
    sink.send(Message::Text(ASK_USAGE.into())).await.map_err(|e| e.to_string())?;

    let (out, mut outbox) = mpsc::channel::<Out>(256);
    let mut devices: Devices = HashMap::new();
    let mut ping = tokio::time::interval(Duration::from_secs(30));
    loop {
        tokio::select! {
            msg = stream.next() => match msg.ok_or(RELAY_CLOSED)?.map_err(|e| e.to_string())? {
                Message::Binary(frame) => {
                    if let Some(tx) = frame.get(..8).and_then(|id| devices.get(id)) {
                        let _ = tx.send(frame[8..].to_vec());
                    }
                }
                Message::Text(text) => relay_said(app, &text, &mut devices, &out),
                Message::Close(frame) => return Err(close_reason(frame)),
                _ => {}
            },
            Some(sent) = outbox.recv() => sink.send(outgoing(sent, &mut devices)).await.map_err(|e| e.to_string())?,
            _ = ping.tick() => {
                sink.send(Message::Ping(Default::default())).await.map_err(|e| e.to_string())?;
                sink.send(Message::Text(ASK_USAGE.into())).await.map_err(|e| e.to_string())?;
            }
        }
    }
}

/// Proves to the relay that this Mac holds the room's key, by signing its challenge.
async fn claim<K, S>(keys: &Keys, sink: &mut K, stream: &mut S) -> Result<(), String>
where
    K: futures_util::Sink<Message, Error = WsError> + Unpin,
    S: futures_util::Stream<Item = Result<Message, WsError>> + Unpin,
{
    let challenge = expect(stream, "challenge").await?;
    let challenge = challenge.as_str().ok_or("The relay sent no challenge.")?;
    let signature = keys.sign(&format!("harness-relay-claim:{}:{challenge}", keys.room))?;
    let claim = serde_json::json!({ "signature": signature }).to_string();
    sink.send(Message::Text(claim.into())).await.map_err(|e| e.to_string())?;
    expect(stream, "claimed").await.map(drop)
}

/// The relay's `{"open"}` starts a session for a device that joined the room; `{"closed"}` forgets one that left;
/// `{"usage"}` is its usage report.
fn relay_said(app: &AppHandle, text: &str, devices: &mut Devices, out: &mpsc::Sender<Out>) {
    let mut msg: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    if let Some(Ok(report)) = msg.get_mut("usage").map(|u| serde_json::from_value(u.take())) {
        return save_report(app, report);
    }
    if let Some(id) = msg["open"].as_str().and_then(device_id) {
        let (tx, inbound) = mpsc::unbounded_channel();
        devices.insert(id, tx);
        tauri::async_runtime::spawn(session::run(app.clone(), Device { id, inbound, link: out.clone() }));
    } else if let Some(id) = msg["closed"].as_str().and_then(device_id) {
        devices.remove(&id);
    }
}

/// What a session's frame or close becomes on the relay socket.
fn outgoing(sent: Out, devices: &mut Devices) -> Message {
    match sent {
        Out::Frame(id, bytes) => Message::Binary([&id[..], &bytes].concat().into()),
        Out::Close(id) => {
            devices.remove(&id);
            Message::Text(serde_json::json!({ "close": hex(&id) }).to_string().into())
        }
        Out::Phone(id, key) => Message::Text(serde_json::json!({ "phone": hex(&id), "key": key }).to_string().into()),
    }
}

fn close_reason(frame: Option<CloseFrame>) -> String {
    frame.map(|f| f.reason.to_string()).unwrap_or_else(|| RELAY_CLOSED.into())
}

/// Waits for the relay's text message with `field`, and gives its value.
async fn expect<S>(stream: &mut S, field: &str) -> Result<serde_json::Value, String>
where
    S: futures_util::Stream<Item = Result<Message, WsError>> + Unpin,
{
    loop {
        match stream.next().await.ok_or(RELAY_CLOSED)?.map_err(|e| e.to_string())? {
            Message::Text(text) => {
                let mut msg: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                if let Some(value) = msg.get_mut(field) {
                    return Ok(value.take());
                }
            }
            Message::Close(frame) => return Err(close_reason(frame)),
            _ => {}
        }
    }
}

pub(super) fn device_id(text: &str) -> Option<DeviceId> {
    let bytes: Vec<u8> = (0..text.len()).step_by(2).map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok()).collect::<Option<_>>()?;
    bytes.try_into().ok()
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
