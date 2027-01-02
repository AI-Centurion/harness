//! The helper programs (Go) that link the user's messaging accounts, one for each service. Harness starts a helper, gives
//! it one JSON command per line and reads one JSON event per line; the helper ends with Harness, as its input closes.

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

use super::media_file::{self, MediaFile};
use super::store::{self, Conversation, Message};
use super::MessagingEnabled;
use crate::commands::settings::data_dir;
use crate::{db, with_db, Db};

/// A messaging service and the helper that links it.
pub struct Service {
    /// As in the inbox's tables, and the folder its session is in.
    pub id: &'static str,
    pub name: &'static str,
    /// The helper's source folder in the repository.
    pub source: &'static str,
    /// Given to the helper before its folder.
    pub arguments: &'static [&'static str],
    /// Given to the helper after its folder while no account is linked.
    pub link_argument: Option<&'static str>,
}

#[derive(Serialize, Clone)]
pub struct Status {
    /// unlinked, starting, linking, connecting, connected or disconnected.
    pub state: String,
    /// While linking: what the QR code to scan holds.
    pub code: Option<String>,
    /// While linking: the emoji to tap on the phone.
    pub emoji: Option<String>,
    /// The linked account, once connected.
    pub account: Option<String>,
    pub error: Option<String>,
}

pub struct Helper {
    pub service: &'static Service,
    status: Mutex<Status>,
    input: Mutex<Option<ChildStdin>>,
    answers: Mutex<HashMap<i64, Sender<Value>>>,
    next_request: AtomicI64,
    running: AtomicBool,
}

impl Helper {
    pub fn new(service: &'static Service) -> Helper {
        Helper {
            service,
            status: Mutex::new(Status { state: "unlinked".into(), code: None, emoji: None, account: None, error: None }),
            input: Mutex::new(None),
            answers: Mutex::default(),
            next_request: AtomicI64::new(1),
            running: AtomicBool::new(false),
        }
    }

    /// The service's name, as the user knows it.
    pub fn name(&self) -> &'static str {
        self.service.name
    }

    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }

    fn set_state(&self, state: &str, error: Option<String>) {
        let mut s = self.status.lock().unwrap();
        s.state = state.into();
        s.code = None;
        s.emoji = None;
        s.error = error;
    }

    /// Whether the helper runs and takes commands.
    pub fn is_ready(&self) -> bool {
        self.input.lock().unwrap().is_some()
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Ends the helper, as its input closes. With no account linked, `why` shows.
    pub fn stop(&self, why: Option<String>) {
        self.set_state("unlinked", why);
        *self.input.lock().unwrap() = None;
    }

    /// Gives the helper `command` and waits for its answer.
    pub fn ask(&self, mut command: Value) -> Result<Value, String> {
        let name = self.service.name;
        let request = self.next_request.fetch_add(1, Ordering::Relaxed);
        command["request"] = json!(request);
        let (answer, answered) = channel();
        self.answers.lock().unwrap().insert(request, answer);
        let written = match self.input.lock().unwrap().as_mut() {
            Some(input) => writeln!(input, "{command}").map_err(|e| e.to_string()),
            None => Err(format!("{name} is not connected.")),
        };
        let result = written.and_then(|_| answered.recv_timeout(Duration::from_secs(100)).map_err(|_| format!("{name} did not answer.")));
        self.answers.lock().unwrap().remove(&request);
        let result = result?;
        match result["error"].as_str() {
            Some(e) => Err(e.into()),
            None => Ok(result),
        }
    }

    /// The settings key that says an account is linked, so the helper starts with Harness.
    fn linked_key(&self) -> String {
        format!("{}_linked", self.service.id)
    }

    pub fn is_linked(&self, app: &AppHandle) -> bool {
        with_db(&app.state::<Db>(), |c| db::get_setting(c, &self.linked_key())).ok().flatten().as_deref() == Some("true")
    }

    fn set_linked(&self, app: &AppHandle, linked: bool) {
        if let Err(e) = with_db(&app.state::<Db>(), |c| db::set_setting(c, &self.linked_key(), if linked { "true" } else { "false" })) {
            eprintln!("Could not save whether {} is linked: {e}", self.service.name);
        }
    }

    /// Starts the helper unless it runs. While an account is linked, a helper that stops is started again.
    /// Does nothing while messaging is not enabled.
    pub fn start(&'static self, app: &AppHandle) {
        if !app.state::<MessagingEnabled>().0 || self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        self.set_state("starting", None);
        std::thread::spawn(move || {
            loop {
                let run = self.run(&app);
                *self.input.lock().unwrap() = None;
                self.answers.lock().unwrap().clear();
                if !self.is_linked(&app) {
                    // The helper's own reason stays, when it gave one.
                    let why = run.err().or_else(|| self.status().error);
                    self.set_state("unlinked", why);
                    break;
                }
                // The helper's own reason says more than that it stopped.
                let why = run.err().or_else(|| self.status().error).unwrap_or_else(|| format!("The {} helper stopped; starting it again.", self.service.name));
                self.set_state("disconnected", Some(why));
                std::thread::sleep(Duration::from_secs(5));
            }
            self.running.store(false, Ordering::SeqCst);
        });
    }

    /// Runs the helper until it ends, handling its events.
    fn run(&self, app: &AppHandle) -> Result<(), String> {
        let name = self.service.name;
        let folder = data_dir(app)?.join(self.service.id);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let log = std::fs::File::create(folder.join("helper.log")).map_err(|e| e.to_string())?;
        let mut child = Command::new(build(self.service, &folder)?)
            .args(self.service.arguments)
            .arg(&folder)
            .args(self.service.link_argument.filter(|_| !self.is_linked(app)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(log)
            .spawn()
            .map_err(|e| format!("Could not start the {name} helper: {e}"))?;
        *self.input.lock().unwrap() = child.stdin.take();
        for line in BufReader::new(child.stdout.take().ok_or("The helper has no output.")?).lines() {
            let Ok(line) = line else { break };
            match serde_json::from_str(&line) {
                Ok(event) => self.on_event(app, event),
                Err(e) => eprintln!("Unreadable event from the {name} helper: {e}"),
            }
        }
        let _ = child.kill();
        child.wait().map(|_| ()).map_err(|e| e.to_string())
    }

    fn on_event(&self, app: &AppHandle, event: Value) {
        let field = |name: &str| event[name].as_str().map(String::from);
        let db = app.state::<Db>();
        match event["type"].as_str() {
            Some("state") => {
                let now = field("state").unwrap_or_default();
                if now == "unlinked" {
                    self.set_linked(app, false);
                }
                let mut s = self.status.lock().unwrap();
                s.state = now;
                s.code = field("code");
                s.emoji = field("emoji");
                s.error = field("error");
                if let Some(account) = field("account") {
                    s.account = Some(account);
                }
            }
            // A new link may be another account; the phone sends its chats again.
            Some("linked") => {
                self.set_linked(app, true);
                self.set_state("connecting", None);
                if let Err(e) = with_db(&db, |c| store::clear(c, self.service.id)) {
                    eprintln!("Could not clear the last {} account's messages: {e}", self.service.name);
                }
            }
            Some("update") => {
                let saved = serde_json::from_value(event).map_err(|e| e.to_string()).and_then(|u| with_db(&db, |c| store::save(c, self.service.id, &u)));
                if let Err(e) = saved {
                    eprintln!("Could not save {} messages: {e}", self.service.name);
                }
            }
            Some("answer") => {
                if let Some(waiting) = event["request"].as_i64().and_then(|r| self.answers.lock().unwrap().remove(&r)) {
                    let _ = waiting.send(event);
                }
            }
            _ => {}
        }
    }

    /// Cancels linking; with an account linked, removes this device from it, and Harness's copy of its chats.
    pub fn unlink(&self, app: &AppHandle) -> Result<(), String> {
        if !self.is_linked(app) {
            self.stop(None);
            return Ok(());
        }
        // Before the helper ends, so that it is not started again.
        self.set_linked(app, false);
        if let Err(e) = self.ask(json!({ "type": "unlink" })) {
            self.set_linked(app, true);
            return Err(e);
        }
        with_db(&app.state::<Db>(), |c| store::clear(c, self.service.id))
    }

    pub fn send(&self, to: &Conversation, text: &str) -> Result<(), String> {
        self.ask(json!({ "type": "send", "conversation": to.address, "text": text })).map(|_| ())
    }

    pub fn mark_read(&self, conversation: &Conversation, messages: &[Message]) -> Result<(), String> {
        let messages: Vec<Value> = messages.iter().map(|m| json!({ "id": m.service_id, "service_data": m.service_data })).collect();
        self.ask(json!({ "type": "read", "conversation": conversation.address, "messages": messages })).map(|_| ())
    }

    /// The message's media, as a file on this Mac.
    pub fn download(&self, from: &Conversation, message: &Message) -> Result<MediaFile, String> {
        let command = json!({ "type": "download", "conversation": from.address, "message_id": message.service_id, "service_data": message.service_data });
        let answer = self.ask(command)?;
        let file = answer["file"].as_str().ok_or_else(|| format!("{} gave no file.", self.service.name))?;
        media_file::ready_to_open(Path::new(file), &message.mime, &message.file_name)
    }
}

/// Builds the helper from this checkout, which takes a moment when nothing changed.
// proof of concept: bundle the built helpers with the app, as harness-command is, before a release carries this.
fn build(service: &Service, folder: &Path) -> Result<PathBuf, String> {
    let name = service.name;
    if !cfg!(debug_assertions) {
        return Err(format!("{name} works only in a development build so far."));
    }
    let program = folder.join("helper");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(service.source);
    // mautrix needs Go's second JSON library, which Go 1.26 still counts as an experiment.
    let built = Command::new("go")
        .current_dir(source)
        .env("GOEXPERIMENT", "jsonv2")
        .args(["build", "-o"])
        .arg(&program)
        .arg(".")
        .output()
        .map_err(|e| format!("Could not run Go to build the {name} helper: {e}"))?;
    if !built.status.success() {
        return Err(format!("The {name} helper did not build: {}", String::from_utf8_lossy(&built.stderr)));
    }
    Ok(program)
}
