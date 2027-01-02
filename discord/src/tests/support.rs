//! The helper running against the stand-in, as Harness runs it: commands in, events out, in a folder of its own.

use std::io::{BufReader, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::fake_discord::FakeDiscord;
use crate::gateway::Timing;
use crate::protocol::Output;
use crate::session::{Session, SessionFile, Token};
use crate::start::{run, Start};

/// The made-up token the tests sign in with.
pub const TOKEN: &str = "made-up-token.for-tests";

/// Harness's side of the helper's input: lines sent on a channel.
struct Input {
    lines: Receiver<String>,
    pending: Vec<u8>,
}

impl Read for Input {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pending.is_empty() {
            match self.lines.recv() {
                Ok(line) => self.pending = format!("{line}\n").into_bytes(),
                Err(_) => return Ok(0),
            }
        }
        let n = buf.len().min(self.pending.len());
        buf[..n].copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        Ok(n)
    }
}

#[derive(Clone, Default)]
struct Written(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Written {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub struct RunningHelper {
    input: Option<Sender<String>>,
    written: Written,
    ended: Arc<AtomicBool>,
    thread: Option<JoinHandle<Result<(), String>>>,
    pub folder: PathBuf,
    next_request: i64,
}

/// A new, empty folder for the test called `name`.
pub fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("harness-discord-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

pub fn saved_session() -> Session {
    Session { token: Token::new(TOKEN).unwrap(), user: super::made_up::ME.into() }
}

impl RunningHelper {
    /// Starts the helper in a new folder for `name`: linking afresh, or with `saved` as its saved sign-in.
    pub fn start(fake: &FakeDiscord, name: &str, link: bool, saved: Option<Session>) -> RunningHelper {
        let folder = folder(name);
        if let Some(session) = saved {
            SessionFile::in_folder(&folder).save(&session).unwrap();
        }
        let (input, lines) = channel();
        let written = Written::default();
        let ended = Arc::new(AtomicBool::new(false));
        let noted = ended.clone();
        let start = Start {
            folder: folder.clone(),
            link,
            endpoints: fake.endpoints.clone(),
            timing: Timing { first_retry: Duration::from_millis(50), longest_retry: Duration::from_millis(200) },
            output: Output::new(written.clone()),
            end: Box::new(move || noted.store(true, Ordering::SeqCst)),
        };
        let thread = std::thread::spawn(move || run(start, BufReader::new(Input { lines, pending: Vec::new() })));
        RunningHelper { input: Some(input), written, ended, thread: Some(thread), folder, next_request: 1 }
    }

    /// Sends `command`, numbered; gives its number.
    pub fn command(&mut self, mut command: Value) -> i64 {
        let request = self.next_request;
        self.next_request += 1;
        command["request"] = request.into();
        self.input.as_ref().unwrap().send(command.to_string()).unwrap();
        request
    }

    /// Sends `command` and waits for its answer.
    pub fn ask(&mut self, command: Value) -> Value {
        let request = self.command(command);
        self.wait_for(|e| e["type"] == "answer" && e["request"] == request)
    }

    pub fn output(&self) -> String {
        String::from_utf8_lossy(&self.written.0.lock().unwrap()).into_owned()
    }

    pub fn events(&self) -> Vec<Value> {
        self.output().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
    }

    /// The first event that `matches`, waiting up to ten seconds for it.
    pub fn wait_for(&self, matches: impl Fn(&Value) -> bool) -> Value {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(10) {
            if let Some(found) = self.events().into_iter().find(|e| matches(e)) {
                return found;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("no such event came; the helper said:\n{}", self.output());
    }

    /// The update holding the message `id`.
    pub fn message(&self, id: &str) -> (Value, Value) {
        let update = self.wait_for(|e| e["messages"].as_array().is_some_and(|m| m.iter().any(|m| m["id"] == id)));
        let message = update["messages"].as_array().unwrap().iter().find(|m| m["id"] == id).unwrap().clone();
        (update, message)
    }

    /// Whether the helper said it ends.
    pub fn has_ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }

    /// Closes the helper's input, as Harness does when it quits, and gives how the helper ended.
    pub fn close(mut self) -> Result<(), String> {
        self.input.take();
        self.thread.take().unwrap().join().unwrap()
    }
}

impl Drop for RunningHelper {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
