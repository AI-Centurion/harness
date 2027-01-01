//! WhatsApp, as a linked device of the user's own account, through the helper program in `whatsapp/` (Go, on the
//! whatsmeow library). Harness starts the helper, gives it one JSON command per line and reads one JSON event per line;
//! the helper ends with Harness, as its input closes.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::store::{self, Conversation, Message};
use crate::commands::settings::data_dir;
use crate::{db, with_db, Db};

pub const SERVICE: &str = "whatsapp";
/// The settings key that says an account is linked, so the helper starts with Harness.
const LINKED_KEY: &str = "whatsapp_linked";

#[derive(Serialize, Clone)]
pub struct Status {
    /// unlinked, starting, linking, connecting, connected or disconnected.
    pub state: String,
    /// While linking: what the QR code to scan holds.
    pub code: Option<String>,
    /// The linked phone number, once connected.
    pub account: Option<String>,
    pub error: Option<String>,
}

pub struct Whatsapp {
    /// Whether WhatsApp is on for this user (feature_flags.rs). While it is off, no helper runs and Harness shows nothing of it.
    pub enabled: bool,
    status: Mutex<Status>,
    input: Mutex<Option<ChildStdin>>,
    answers: Mutex<HashMap<i64, Sender<Value>>>,
    next_request: AtomicI64,
    running: AtomicBool,
}

impl Whatsapp {
    fn new(enabled: bool) -> Self {
        Whatsapp {
            enabled,
            status: Mutex::new(Status { state: "unlinked".into(), code: None, account: None, error: None }),
            input: Mutex::new(None),
            answers: Mutex::default(),
            next_request: AtomicI64::new(1),
            running: AtomicBool::new(false),
        }
    }

    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }

    fn set_state(&self, state: &str, error: Option<String>) {
        let mut s = self.status.lock().unwrap();
        s.state = state.into();
        s.code = None;
        s.error = error;
    }

    /// Gives the helper `command` and waits for its answer.
    fn ask(&self, mut command: Value) -> Result<Value, String> {
        let request = self.next_request.fetch_add(1, Ordering::Relaxed);
        command["request"] = json!(request);
        let (answer, answered) = channel();
        self.answers.lock().unwrap().insert(request, answer);
        let written = match self.input.lock().unwrap().as_mut() {
            Some(input) => writeln!(input, "{command}").map_err(|e| e.to_string()),
            None => Err("WhatsApp is not connected.".into()),
        };
        let result = written.and_then(|_| answered.recv_timeout(Duration::from_secs(100)).map_err(|_| "WhatsApp did not answer.".to_string()));
        self.answers.lock().unwrap().remove(&request);
        let result = result?;
        match result["error"].as_str() {
            Some(e) => Err(e.into()),
            None => Ok(result),
        }
    }
}

/// At Harness's start: starts the helper when WhatsApp is `enabled` and an account is linked.
pub fn start(app: &AppHandle, enabled: bool) {
    app.manage(Whatsapp::new(enabled));
    let db = app.state::<Db>();
    if let Err(e) = with_db(&db, store::create_tables) {
        eprintln!("Could not make the inbox's tables: {e}");
    }
    if is_linked(app) {
        link(app);
    }
}

fn is_linked(app: &AppHandle) -> bool {
    with_db(&app.state::<Db>(), |c| db::get_setting(c, LINKED_KEY)).ok().flatten().as_deref() == Some("true")
}

fn set_linked(app: &AppHandle, linked: bool) {
    if let Err(e) = with_db(&app.state::<Db>(), |c| db::set_setting(c, LINKED_KEY, if linked { "true" } else { "false" })) {
        eprintln!("Could not save whether WhatsApp is linked: {e}");
    }
}

/// `conversations` without WhatsApp's unless it is `enabled`.
pub fn visible_conversations(conversations: Vec<Conversation>, enabled: bool) -> Vec<Conversation> {
    conversations.into_iter().filter(|c| enabled || c.service != SERVICE).collect()
}

/// Starts the helper unless it runs; with no account linked, it shows a code to scan. While an account is linked, a
/// helper that stops is started again. Does nothing while WhatsApp is not enabled.
pub fn link(app: &AppHandle) {
    let state = app.state::<Whatsapp>();
    if !state.enabled || state.running.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<Whatsapp>();
        loop {
            state.set_state("starting", None);
            let run = run_helper(&app);
            *state.input.lock().unwrap() = None;
            state.answers.lock().unwrap().clear();
            if !is_linked(&app) {
                // The helper's own reason stays, when it gave one.
                let why = run.err().or_else(|| state.status().error);
                state.set_state("unlinked", why);
                break;
            }
            state.set_state("disconnected", Some(run.err().unwrap_or_else(|| "The WhatsApp helper stopped; starting it again.".into())));
            std::thread::sleep(Duration::from_secs(5));
        }
        state.running.store(false, Ordering::SeqCst);
    });
}

/// Runs the helper until it ends, handling its events.
fn run_helper(app: &AppHandle) -> Result<(), String> {
    let folder = data_dir(app)?.join("whatsapp");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let log = std::fs::File::create(folder.join("helper.log")).map_err(|e| e.to_string())?;
    let mut child = Command::new(build_helper(&folder)?)
        .arg(&folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(log)
        .spawn()
        .map_err(|e| format!("Could not start the WhatsApp helper: {e}"))?;
    let state = app.state::<Whatsapp>();
    *state.input.lock().unwrap() = child.stdin.take();
    for line in BufReader::new(child.stdout.take().ok_or("The WhatsApp helper has no output.")?).lines() {
        let Ok(line) = line else { break };
        match serde_json::from_str(&line) {
            Ok(event) => on_event(app, &state, event),
            Err(e) => eprintln!("Unreadable event from the WhatsApp helper: {e}"),
        }
    }
    let _ = child.kill();
    child.wait().map(|_| ()).map_err(|e| e.to_string())
}

/// Builds the helper from this checkout, which takes a moment when nothing changed.
// proof of concept: bundle the built helper with the app, as harness-command is, before a release carries this.
fn build_helper(folder: &Path) -> Result<PathBuf, String> {
    if !cfg!(debug_assertions) {
        return Err("WhatsApp works only in a development build so far.".into());
    }
    let program = folder.join("harness-whatsapp");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/../whatsapp");
    let built = Command::new("go").current_dir(source).arg("build").arg("-o").arg(&program).arg(".").output().map_err(|e| format!("Could not run Go to build the WhatsApp helper: {e}"))?;
    if !built.status.success() {
        return Err(format!("The WhatsApp helper did not build: {}", String::from_utf8_lossy(&built.stderr)));
    }
    Ok(program)
}

fn on_event(app: &AppHandle, state: &Whatsapp, event: Value) {
    let field = |name: &str| event[name].as_str().map(String::from);
    let db = app.state::<Db>();
    match event["type"].as_str() {
        Some("state") => {
            let now = field("state").unwrap_or_default();
            if now == "unlinked" {
                set_linked(app, false);
            }
            let mut s = state.status.lock().unwrap();
            s.state = now;
            s.code = field("code");
            s.error = field("error");
            if let Some(account) = field("account") {
                s.account = Some(account);
            }
        }
        // A new link may be another account; the phone sends its chats again.
        Some("linked") => {
            set_linked(app, true);
            if let Err(e) = with_db(&db, |c| store::clear(c, SERVICE)) {
                eprintln!("Could not clear the last WhatsApp account's messages: {e}");
            }
        }
        Some("update") => {
            let saved = serde_json::from_value(event).map_err(|e| e.to_string()).and_then(|u| with_db(&db, |c| store::save(c, SERVICE, &u)));
            if let Err(e) = saved {
                eprintln!("Could not save WhatsApp messages: {e}");
            }
        }
        Some("answer") => {
            if let Some(waiting) = event["request"].as_i64().and_then(|r| state.answers.lock().unwrap().remove(&r)) {
                let _ = waiting.send(event);
            }
        }
        _ => {}
    }
}

/// Stops showing the code when linking; otherwise removes this device from the account, and Harness's copy of its chats.
pub fn unlink(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<Whatsapp>();
    if !is_linked(app) {
        // Its input closing ends the helper.
        *state.input.lock().unwrap() = None;
        return Ok(());
    }
    state.ask(json!({ "type": "unlink" }))?;
    set_linked(app, false);
    with_db(&app.state::<Db>(), |c| store::clear(c, SERVICE))
}

pub fn send(app: &AppHandle, to: &Conversation, text: &str) -> Result<(), String> {
    app.state::<Whatsapp>().ask(json!({ "type": "send", "conversation": to.address, "text": text })).map(|_| ())
}

pub fn mark_read(app: &AppHandle, messages: &[Message]) -> Result<(), String> {
    let messages: Vec<Value> = messages.iter().map(|m| json!({ "id": m.service_id, "service_data": m.service_data })).collect();
    app.state::<Whatsapp>().ask(json!({ "type": "read", "messages": messages })).map(|_| ())
}

/// The path of the message's media on this Mac.
pub fn download(app: &AppHandle, from: &Conversation, message: &Message) -> Result<PathBuf, String> {
    let command = json!({ "type": "download", "conversation": from.address, "message_id": message.service_id, "service_data": message.service_data });
    let answer = app.state::<Whatsapp>().ask(command)?;
    answer["file"].as_str().map(PathBuf::from).ok_or_else(|| "WhatsApp gave no file.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conversation(service: &str) -> Conversation {
        Conversation {
            id: 1,
            service: service.into(),
            address: String::new(),
            name: "Maria".into(),
            group: false,
            muted: false,
            unread: 0,
            last_text: String::new(),
            last_kind: "text".into(),
            last_from_me: false,
            last_at: 0,
            tab_opened_at: None,
        }
    }

    #[test]
    fn whatsapp_conversations_show_only_while_it_is_enabled() {
        let services = |enabled| visible_conversations(vec![conversation(SERVICE), conversation("other")], enabled).into_iter().map(|c| c.service).collect::<Vec<_>>();
        assert_eq!(services(true), [SERVICE, "other"]);
        assert_eq!(services(false), ["other"]);
    }
}
