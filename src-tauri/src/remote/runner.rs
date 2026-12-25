//! The connection of a GitHub runner doing one task (relay_link.rs hands over the ones the relay calls runners). It is
//! the Noise tunnel a phone uses, with nothing a phone may do: the runner is let in only by the key of its run
//! (keys.rs), and all it can send is more of its task's files (files.rs). Any other message closes the connection.
//!
//! The runner's handshake names its run and how much of the inbox and session file it has. This Mac answers with how
//! much it holds of each file the runner writes, so neither side loses or repeats anything across a dropped connection,
//! then sends what to start `claude` with, and the inbox as it grows, each image a line names ahead of the line
//! (images.rs).

use serde_json::json;

use super::*;

mod files;
mod images;
mod access;
mod keys;
mod token;
pub(crate) use access::*;
use files::{Held, RunFiles};
pub(crate) use keys::*;

/// How often the inbox is looked at for new messages, and the run for having ended.
const LOOK: Duration = Duration::from_millis(300);

pub(super) async fn run(app: AppHandle, mut device: Device) {
    if let Some((files, has, cipher)) = handshake(&app, &mut device).await {
        let tokens = token::tokens(app.clone(), files.run.repository_folder.clone());
        Carry { device: &mut device, files, cipher }.run(has, tokens).await;
    }
    let _ = device.link.send(Out::Close(device.id)).await;
}

async fn handshake(app: &AppHandle, device: &mut Device) -> Option<(RunFiles, Held, Cipher)> {
    let first = device.inbound.recv().await?;
    let mac = keys(app).ok()?;
    let (responder, payload, key) = Responder::read(&mac.noise_private, &first).ok()?;
    let secret = with_db(&app.state::<Db>(), run_secret).ok()?;
    let admitted = admit(&secret, &key, &payload);
    let answer = match &admitted {
        Ok((files, _)) => json!({ "held": files.held() }),
        Err(refused) => json!({ "refused": refused }),
    };
    let (msg2, cipher) = responder.answer(answer.to_string().as_bytes()).ok()?;
    device.link.send(Out::Frame(device.id, msg2)).await.ok()?;
    let (files, has) = admitted.ok()?;
    Some((files, has, cipher))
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

struct Carry<'a> {
    device: &'a mut Device,
    files: RunFiles,
    cipher: Cipher,
}

impl Carry<'_> {
    /// Carries the files both ways until the connection drops, the runner sends something else, or its run ends.
    async fn run(mut self, mut has: Held, mut tokens: mpsc::Receiver<String>) {
        let mut assembler = Assembler::default();
        let mut look = tokio::time::interval(LOOK);
        if !self.send(Msg::new(json!({ "op": "launch" }), self.files.launch())).await {
            return;
        }
        loop {
            let open = tokio::select! {
                frame = self.device.inbound.recv() => self.arrived(&mut assembler, frame),
                _ = look.tick() => self.look(&mut has).await,
                Some(token) = tokens.recv() => self.send(Msg::new(json!({ "op": "token" }), token.into_bytes())).await,
            };
            if !open {
                return;
            }
        }
    }

    fn arrived(&mut self, assembler: &mut Assembler, frame: Option<Vec<u8>>) -> bool {
        let Some(plain) = frame.and_then(|f| self.cipher.open(&f)) else { return false };
        match assembler.take(&plain) {
            Ok(Arrived::Part) => true,
            Ok(Arrived::Message { msg, .. }) => self.files.take(&msg).is_ok(),
            _ => false,
        }
    }

    /// Sends what the runner does not have yet; tells it to stop once its run has ended.
    async fn look(&mut self, has: &mut Held) -> bool {
        if self.files.ended() {
            self.send(Msg::new(json!({ "op": "stop" }), [])).await;
            return false;
        }
        while let Some(msg) = self.files.unsent(has) {
            if !self.send(msg).await {
                return false;
            }
        }
        true
    }

    async fn send(&mut self, msg: Msg) -> bool {
        for plain in frames(1, &msg, false) {
            let Ok(sealed) = self.cipher.seal(&plain) else { return false };
            if self.device.link.send(Out::Frame(self.device.id, sealed)).await.is_err() {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
