//! The helper programs that link the user's messaging accounts, one for each service. Harness starts a helper, gives
//! it one JSON command per line and reads one JSON event per line; the helper ends with Harness, as its input closes.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::helper_build::{build_helper, HelperSource};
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
    /// Where the helper's source is in the repository.
    pub source: HelperSource,
    /// Given to the helper before its folder.
    pub arguments: &'static [&'static str],
    /// Given to the helper after its folder while no account is linked.
    pub link_argument: Option<&'static str>,
    /// Reads the environment variables the helper is started with, such as the account's API keys. Its error, as when
    /// a key is missing, shows in place of starting the helper.
    pub environment: Option<HelperEnvironment>,
}

pub type HelperEnvironment = fn(&Db) -> Result<Vec<(&'static str, String)>, String>;

#[derive(Serialize, Clone)]
pub struct Status {
    /// unlinked, starting, linking, password (waiting for the account's two-step password), connecting, connected or
    /// disconnected.
    pub state: String,
    /// While linking: what the QR code to scan holds.
    pub code: Option<String>,
    /// While linking: the emoji to tap on the phone.
    pub emoji: Option<String>,
    /// While asking for the two-step password: the hint the user gave with it, if any.
    pub password_hint: Option<String>,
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
            status: Mutex::new(Status { state: "unlinked".into(), code: None, emoji: None, password_hint: None, account: None, error: None }),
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
        s.password_hint = None;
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

    /// Gives the helper `command` and waits up to 100 seconds for its answer.
    pub fn ask(&self, command: Value) -> Result<Value, String> {
        self.ask_within(command, Some(Duration::from_secs(100)))
    }

    /// Gives the helper `command` and waits for its answer: up to `time_limit`, or with None until the helper answers
    /// or stops.
    fn ask_within(&self, mut command: Value, time_limit: Option<Duration>) -> Result<Value, String> {
        let name = self.service.name;
        let request = self.next_request.fetch_add(1, Ordering::Relaxed);
        command["request"] = json!(request);
        let (answer, answered) = channel();
        self.answers.lock().unwrap().insert(request, answer);
        let written = match self.input.lock().unwrap().as_mut() {
            Some(input) => writeln!(input, "{command}").map_err(|e| e.to_string()),
            None => Err(format!("{name} is not connected.")),
        };
        let result = written.and_then(|_| {
            let answer = match time_limit {
                Some(limit) => answered.recv_timeout(limit).ok(),
                // Ends once the helper stops, as its answers are cleared then (`run_program`).
                None => answered.recv().ok(),
            };
            answer.ok_or_else(|| format!("{name} did not answer."))
        });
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

    pub fn is_linked(&self, db: &Db) -> bool {
        with_db(db, |c| db::get_setting(c, &self.linked_key())).ok().flatten().as_deref() == Some("true")
    }

    fn set_linked(&self, db: &Db, linked: bool) {
        if let Err(e) = with_db(db, |c| db::set_setting(c, &self.linked_key(), if linked { "true" } else { "false" })) {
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
                if !self.is_linked(&app.state::<Db>()) {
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

    /// Builds the helper if needed, and runs it until it ends.
    fn run(&self, app: &AppHandle) -> Result<(), String> {
        let folder = data_dir(app)?.join(self.service.id);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let program = build_helper(self.service.name, &self.service.source, &folder)?;
        self.run_program(&app.state::<Db>(), &program, &folder)
    }

    /// Runs `program` with the service's arguments until it ends, handling its events.
    fn run_program(&self, db: &Db, program: &Path, folder: &Path) -> Result<(), String> {
        let name = self.service.name;
        let environment = self.service.environment.map_or(Ok(Vec::new()), |read| read(db))?;
        let log = std::fs::File::create(folder.join("helper.log")).map_err(|e| e.to_string())?;
        let mut child = Command::new(program)
            .args(self.service.arguments)
            .arg(folder)
            .args(self.service.link_argument.filter(|_| !self.is_linked(db)))
            .envs(environment)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(log)
            .spawn()
            .map_err(|e| format!("Could not start the {name} helper: {e}"))?;
        *self.input.lock().unwrap() = child.stdin.take();
        for line in BufReader::new(child.stdout.take().ok_or("The helper has no output.")?).lines() {
            let Ok(line) = line else { break };
            match serde_json::from_str(&line) {
                Ok(event) => self.on_event(db, event),
                Err(e) => eprintln!("Unreadable event from the {name} helper: {e}"),
            }
        }
        let _ = child.kill();
        // Each command still waiting gets "did not answer" now, however long it would wait.
        self.answers.lock().unwrap().clear();
        child.wait().map(|_| ()).map_err(|e| e.to_string())
    }

    fn on_event(&self, db: &Db, event: Value) {
        let field = |name: &str| event[name].as_str().map(String::from);
        match event["type"].as_str() {
            Some("state") => {
                let now = field("state").unwrap_or_default();
                if now == "unlinked" {
                    self.set_linked(db, false);
                }
                let mut s = self.status.lock().unwrap();
                s.state = now;
                s.code = field("code");
                s.emoji = field("emoji");
                s.password_hint = field("password_hint");
                s.error = field("error");
                if let Some(account) = field("account") {
                    s.account = Some(account);
                }
            }
            // A new link may be another account; the phone sends its chats again.
            Some("linked") => {
                self.set_linked(db, true);
                self.set_state("connecting", None);
                if let Err(e) = with_db(db, |c| store::clear(c, self.service.id)) {
                    eprintln!("Could not clear the last {} account's messages: {e}", self.service.name);
                }
            }
            Some("update") => {
                let saved = serde_json::from_value(event).map_err(|e| e.to_string()).and_then(|u| with_db(db, |c| store::save(c, self.service.id, &u)));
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
    pub fn unlink(&self, db: &Db) -> Result<(), String> {
        if !self.is_linked(db) {
            self.stop(None);
            return Ok(());
        }
        // Before the helper ends, so that it is not started again.
        self.set_linked(db, false);
        if let Err(e) = self.ask(json!({ "type": "unlink" })) {
            self.set_linked(db, true);
            return Err(e);
        }
        with_db(db, |c| store::clear(c, self.service.id))
    }

    pub fn send(&self, to: &Conversation, text: &str) -> Result<(), String> {
        self.ask(json!({ "type": "send", "conversation": to.address, "text": text })).map(|_| ())
    }

    /// Sends the file at `file` as `file_name`, with `caption` as its text when not empty. The helper reads the file
    /// itself, so a large one does not pass through the command line. Uploading a large file can take longer than
    /// `ask`'s 100 seconds, and a send reported as failed while it goes on would be sent twice when tried again, so this
    /// waits until the helper answers or stops.
    pub fn send_file(&self, to: &Conversation, file: &Path, file_name: &str, caption: &str) -> Result<(), String> {
        let command = json!({ "type": "send_file", "conversation": to.address, "file": file, "file_name": file_name, "text": caption });
        self.ask_within(command, None).map(|_| ())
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

#[cfg(test)]
#[path = "helper_tests.rs"]
mod tests;
