//! The connection of a GitHub runner doing one task (relay_link.rs hands over the ones the relay calls runners). It is
//! the Noise tunnel a phone uses, with nothing a phone may do: the runner is let in only by the key of its run
//! (keys.rs), and all it can send is more of its task's files (files.rs), the list of its servers (servers.rs), the
//! answers on connections this Mac opened to them (connections.rs), and its worker's requests to stop its item's
//! automerge (automerge.rs) and to list and tick its brief's boxes (item.rs). Any other message closes the connection.
//!
//! The runner's handshake names its run and how much of the inbox and session file it has. This Mac answers with how
//! much it holds of each file the runner writes, so neither side loses or repeats anything across a dropped connection,
//! then sends what to start `claude` with, and the inbox as it grows, each image a line names ahead of the line
//! (images.rs, carry.rs). The frames go over a direct link while there is one (wire.rs).

use serde_json::json;

use super::*;

mod files;
mod images;
mod access;
mod automerge;
mod carry;
mod item;
mod connections;
mod keys;
mod servers;
mod token;
mod two_paths;
mod wire;
pub(crate) use access::*;
use carry::Carry;
use files::{Held, RunFiles};
pub(crate) use keys::*;
use servers::Connected;
pub(crate) use servers::{port_of, ConnectedRunners};
use wire::Wire;

pub(super) async fn run(app: AppHandle, mut device: Device) {
    if let Some((files, has, cipher)) = handshake(&app, &mut device).await {
        let tokens = token::tokens(app.clone(), files.run.repository_folder.clone());
        let wire = Wire::new(device.id, device.link.clone(), cipher);
        let (leave, leaving) = mpsc::channel(64);
        let (_connected, asked) = Connected::new(&app, &files.run.id);
        let (handle, run_id) = (files.handle.clone(), files.run.id.clone());
        let stop_automerge = automerge::for_run(app.clone(), handle.clone());
        let brief_boxes = item::for_run(app.clone(), handle.clone());
        let save_list = Box::new(move |listed: &[_]| servers::save(&app, &handle, &run_id, listed));
        Carry::new(device.inbound, files, wire, leave, save_list, stop_automerge, brief_boxes).run(has, tokens, asked, leaving).await;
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
    let (msg2, cipher) = responder.answer(handshake_answer(&admitted, replaced).to_string().as_bytes()).ok()?;
    device.link.send(Out::Frame(device.id, msg2)).await.ok()?;
    let (files, has) = admitted.ok().filter(|_| !replaced)?;
    Some((files, has, cipher))
}

/// What the handshake answers a runner `admitted` or refused: that another runner `replaced` it, or how much this Mac
/// holds of each of its files and what else the Mac does for it (its servers, stopping its item's automerge, and listing and ticking its brief's
/// boxes).
fn handshake_answer(admitted: &Result<(RunFiles, Held), &str>, replaced: bool) -> serde_json::Value {
    match admitted {
        Ok(_) if replaced => json!({ "replaced": true }),
        Ok((files, _)) => json!({ "held": files.held(), "servers": true, "automerge": true, "briefBoxes": true }),
        Err(refused) => json!({ "refused": refused }),
    }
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

#[cfg(test)]
mod tests;
#[cfg(test)]
mod server_tests;
#[cfg(test)]
mod carry_tests;
