//! The connection of a GitHub runner doing one task (relay_link.rs hands over the ones the relay calls runners). It is
//! the Noise tunnel a phone uses, with nothing a phone may do: the runner is let in only by the key of its run
//! (keys.rs), and all it can send is more of its task's files (files.rs), the list of its servers (servers.rs), and the
//! answers on connections this Mac opened to them (connections.rs). Any other message closes the connection.
//!
//! The runner's handshake names its run and how much of the inbox and session file it has. This Mac answers with how
//! much it holds of each file the runner writes, so neither side loses or repeats anything across a dropped connection,
//! then sends what to start `claude` with, and the inbox as it grows, each image a line names ahead of the line
//! (images.rs). The frames go over a direct link while there is one (wire.rs).

use serde_json::json;

use super::*;

mod files;
mod images;
mod access;
mod connections;
mod keys;
mod servers;
mod token;
mod two_paths;
mod wire;
pub(crate) use access::*;
use connections::{Connections, Leaving};
use files::{Held, RunFiles};
pub(crate) use keys::*;
use servers::{Ask, Connected};
pub(crate) use servers::{port_of, ConnectedRunners};
use wire::{DirectEvent, Wire, CONTROL, FILES};

/// How often the inbox is looked at for new messages, and the run for having ended.
const LOOK: Duration = Duration::from_millis(300);

pub(super) async fn run(app: AppHandle, mut device: Device) {
    if let Some((files, has, cipher)) = handshake(&app, &mut device).await {
        let tokens = token::tokens(app.clone(), files.run.repository_folder.clone());
        let wire = Wire::new(device.id, device.link.clone(), cipher);
        let (leave, leaving) = mpsc::channel(64);
        Carry { app, inbound: device.inbound, files, wire, connections: Connections::new(leave), ports: Vec::new() }.run(has, tokens, leaving).await;
    }
    let _ = device.link.send(Out::Close(device.id)).await;
}

async fn handshake(app: &AppHandle, device: &mut Device) -> Option<(RunFiles, Held, Cipher)> {
    let first = device.inbound.recv().await?;
    let mac = keys(app).ok()?;
    let (responder, payload, key) = Responder::read(&mac.noise_private, &first).ok()?;
    let secret = with_db(&app.state::<Db>(), run_secret).ok()?;
    let admitted = admit(&secret, &key, &payload);
    let replaced = match &admitted {
        Ok((files, _)) if says_ports_differ(&payload) => another_runner(app, files).await,
        _ => false,
    };
    let answer = match &admitted {
        Ok(_) if replaced => json!({ "replaced": true }),
        Ok((files, _)) => json!({ "held": files.held(), "servers": true }),
        Err(refused) => json!({ "refused": refused }),
    };
    let (msg2, cipher) = responder.answer(answer.to_string().as_bytes()).ok()?;
    device.link.send(Out::Frame(device.id, msg2)).await.ok()?;
    let (files, has) = admitted.ok().filter(|_| !replaced)?;
    Some((files, has, cipher))
}

/// Whether the runner says, before any work, that its network allows no direct link (github-runner/network-check.js).
fn says_ports_differ(payload: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(payload).is_ok_and(|hello| hello["portsDiffer"] == true)
}

/// Asks GitHub for another runner in place of this one; false when this one is to carry on.
async fn another_runner(app: &AppHandle, files: &RunFiles) -> bool {
    let (app, handle, run) = (app.clone(), files.handle.clone(), files.run.clone());
    tokio::task::spawn_blocking(move || crate::queue::replace_runner(&app, &handle, &run)).await.unwrap_or(false)
}

/// The files of the run the handshake's `payload` names, when `key` is that run's, and how far the runner has got.
fn admit(secret: &[u8], key: &[u8], payload: &[u8]) -> Result<(RunFiles, Held), &'static str> {
    let hello: serde_json::Value = serde_json::from_slice(payload).unwrap_or_default();
    let id = hello["run"].as_str().unwrap_or_default();
    if run_public_key(secret, id).is_ok_and(|expected| expected == key) {
        if let Some(files) = RunFiles::of(id) {
            let has = serde_json::from_value(hello["has"].clone()).unwrap_or_default();
            return Ok((files, has));
        }
    }
    Err("No task of this Harness is on that run.")
}

struct Carry {
    app: AppHandle,
    inbound: mpsc::UnboundedReceiver<Vec<u8>>,
    files: RunFiles,
    wire: Wire,
    connections: Connections,
    /// The servers the runner lists, by port: the only ones it is asked for a connection to.
    ports: Vec<u16>,
}

impl Carry {
    /// Carries the files and the servers' connections until the tunnel drops, the runner sends something else, or its
    /// run ends.
    async fn run(mut self, mut has: Held, mut tokens: mpsc::Receiver<String>, mut leaving: mpsc::Receiver<Leaving>) {
        let mut look = tokio::time::interval(LOOK);
        let (_connected, mut asked) = Connected::new(&self.app, &self.files.run.id);
        if !self.wire.send(FILES, &Msg::new(json!({ "op": "launch" }), self.files.launch()), false).await {
            return;
        }
        loop {
            let open = tokio::select! {
                frame = self.inbound.recv() => match frame {
                    Some(frame) => self.arrived(frame, false).await,
                    None => false,
                },
                event = self.wire.direct_event() => match event {
                    DirectEvent::Frame(frame) => self.arrived(frame, true).await,
                    DirectEvent::Lost => self.wire.lose_direct(true).await,
                    DirectEvent::Answered(sdp) => self.wire.send_answer(&sdp).await,
                },
                _ = look.tick() => self.look(&mut has).await && self.wire.confirm().await,
                Some(token) = tokens.recv() => self.wire.send(FILES, &Msg::new(json!({ "op": "token" }), token.into_bytes()), false).await,
                Some(ask) = asked.recv() => self.act(ask).await,
                Some((stream, msg)) = leaving.recv() => self.leave(stream, msg).await,
            };
            if !open {
                return;
            }
        }
    }

    async fn arrived(&mut self, frame: Vec<u8>, over_direct: bool) -> bool {
        let Some(messages) = self.wire.open(frame, over_direct) else { return false };
        for arrived in messages {
            let taken = match arrived {
                Arrived::Part => true,
                Arrived::Message { stream: CONTROL, msg, .. } => self.controlled(&msg).await,
                Arrived::Message { stream: FILES, msg, .. } => self.files.take(&msg).is_ok(),
                Arrived::Message { stream, msg, end } => self.connections.arrived(stream, Some(msg), end).is_ok(),
                Arrived::End(stream) => stream > FILES && self.connections.arrived(stream, None, true).is_ok(),
            };
            if !taken {
                return false;
            }
        }
        !self.wire.confirms_soon() || self.wire.confirm().await
    }

    /// Acts on one of the tunnel's own messages: all a runner can say but for its files and the servers' answers.
    async fn controlled(&mut self, msg: &Msg) -> bool {
        match msg.header["op"].as_str().unwrap_or_default() {
            "servers" => self.listed(msg),
            "rtc" => self.wire.answer(msg.header["sdp"].as_str().unwrap_or_default()).await,
            "received" => {
                self.wire.confirmed(msg.header["upTo"].as_u64().unwrap_or_default());
                true
            }
            "direct lost" => self.wire.lose_direct(false).await,
            _ => false,
        }
    }

    fn listed(&mut self, msg: &Msg) -> bool {
        let Ok(listed) = servers::read_list(&msg.header) else { return false };
        self.ports = listed.iter().filter(|s| s.running).filter_map(|s| servers::port_of(&s.address)).collect();
        if let Err(e) = servers::save(&self.app, &self.files.handle, &self.files.run.id, &listed) {
            eprintln!("remote: could not list a runner's servers: {e}");
        }
        true
    }

    async fn act(&mut self, ask: Ask) -> bool {
        match ask {
            Ask::Stop { port } => self.wire.send(CONTROL, &servers::stop_message(port), false).await,
            Ask::Connect { port, reply } if !self.ports.contains(&port) => {
                let _ = reply.send(Err("The GitHub runner lists no server at that port.".into()));
                true
            }
            Ask::Connect { port, reply } => {
                let (stream, page) = self.connections.open();
                let _ = reply.send(Ok(page));
                self.wire.send(stream, &Msg::new(json!({ "op": "connect", "port": port }), []), false).await
            }
        }
    }

    /// Sends what a connection's tasks have for the runner, unless its stream ended meanwhile.
    async fn leave(&mut self, stream: u32, msg: Option<Msg>) -> bool {
        if !self.connections.sends(stream, msg.is_none()) {
            return true;
        }
        match msg {
            Some(msg) => self.wire.send(stream, &msg, false).await,
            None => self.wire.end(stream).await,
        }
    }

    /// Sends what the runner does not have yet; tells it to stop once its run has ended.
    async fn look(&mut self, has: &mut Held) -> bool {
        if self.files.ended() {
            self.wire.send(FILES, &Msg::new(json!({ "op": "stop" }), []), false).await;
            return false;
        }
        while let Some(msg) = self.files.unsent(has) {
            if !self.wire.send(FILES, &msg, false).await {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod server_tests;
