//! Harness's side of the exchange in tests: starts the helper's run with the stand-in, writes commands to it and
//! reads its events.

use std::io::{PipeWriter, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::stand_in::StandInGoogle;
use crate::client::Timing;
use crate::exchange::Output;
use crate::start::{Start, run};

/// How long a test waits for an event before it fails.
const PATIENCE: Duration = Duration::from_secs(10);

/// The waits of PROTOCOL.md, shortened so that the same steps run in milliseconds.
pub fn fast_timing() -> Timing {
    let ms = Duration::from_millis;
    Timing {
        retry_waits: [ms(5), ms(10)],
        phone_reply: ms(2000),
        slow_reply: ms(1000),
        pairing_answer: ms(1000),
        acknowledgements: ms(50),
        ping_interval: Duration::from_secs(600),
        missed_ping_retry: ms(200),
        ping_reply: ms(300),
        slow_ping_reply: ms(200),
        take_over_waits: [ms(10), ms(10)],
        reconnect_first: ms(20),
        reconnect_step: ms(20),
        down_long: ms(50),
        send_confirmation: ms(300),
        send_retries: [ms(10), ms(10), ms(10)],
        conversation_pages: ms(10),
    }
}

/// A folder of its own for one test, removed afterwards.
pub struct TestFolder(pub PathBuf);

impl TestFolder {
    pub fn new() -> TestFolder {
        TestFolder(std::env::temp_dir().join(format!(
            "harness-google-messages-test-{}",
            crate::crypto::new_uuid()
        )))
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The helper's stdout so far: the events of whole lines, and the start of the next line.
#[derive(Default)]
struct Written {
    events: Vec<Value>,
    unfinished_line: Vec<u8>,
}

/// The helper's stdout, shared with the test, which waits on the condition for new events.
#[derive(Clone, Default)]
struct EventLines(Arc<(Mutex<Written>, Condvar)>);

impl Write for EventLines {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let (lines, changed) = &*self.0;
        let mut lines = lines.lock().unwrap();
        lines.unfinished_line.extend_from_slice(bytes);
        while let Some(end) = lines.unfinished_line.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = lines.unfinished_line.drain(..=end).collect();
            lines
                .events
                .push(serde_json::from_slice(&line).expect("every event line is JSON"));
        }
        changed.notify_all();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub struct RunningHelper {
    input: Option<PipeWriter>,
    events: EventLines,
    finished: Receiver<Result<(), String>>,
    next_request: i64,
}

impl RunningHelper {
    /// Starts the helper on `folder`, with `link` when no account is linked.
    pub fn start(google: &Arc<StandInGoogle>, folder: &TestFolder, link: bool) -> RunningHelper {
        RunningHelper::start_with_timing(google, folder, link, fast_timing())
    }

    pub fn start_with_timing(
        google: &Arc<StandInGoogle>,
        folder: &TestFolder,
        link: bool,
        timing: Timing,
    ) -> RunningHelper {
        let events = EventLines::default();
        let (reader, writer) = std::io::pipe().unwrap();
        let start = Start {
            folder: folder.0.clone(),
            link,
            http: google.clone(),
            timing,
            output: Output::new(events.clone(), link),
        };
        let (done, finished) = channel();
        std::thread::spawn(move || {
            let _ = done.send(run(start, std::io::BufReader::new(reader)));
        });
        RunningHelper {
            input: Some(writer),
            events,
            finished,
            next_request: 0,
        }
    }

    /// Sends `command` with the next request number, and gives that number.
    pub fn send(&mut self, mut command: Value) -> i64 {
        self.next_request += 1;
        command["request"] = json!(self.next_request);
        self.write_line(&command.to_string());
        self.next_request
    }

    pub fn write_line(&mut self, line: &str) {
        let input = self.input.as_mut().expect("input is open");
        input.write_all(format!("{line}\n").as_bytes()).unwrap();
    }

    /// Sends `command` and waits for its answer.
    pub fn ask(&mut self, command: Value) -> Value {
        let request = self.send(command);
        self.wait_for(&format!("the answer to {request}"), |e| {
            e["type"] == "answer" && e["request"] == request
        })
    }

    /// Waits for the first event, from the start, that matches.
    pub fn wait_for(&self, what: &str, matches: impl Fn(&Value) -> bool) -> Value {
        let (lines, changed) = &*self.events.0;
        let until = Instant::now() + PATIENCE;
        let mut lines = lines.lock().unwrap();
        loop {
            if let Some(found) = lines.events.iter().find(|e| matches(e)) {
                return found.clone();
            }
            let left = until.saturating_duration_since(Instant::now());
            assert!(
                !left.is_zero(),
                "no event for {what}; events so far: {:#?}",
                lines.events
            );
            lines = changed.wait_timeout(lines, left).unwrap().0;
        }
    }

    pub fn wait_for_state(&self, state: &str) -> Value {
        self.wait_for(&format!("state {state}"), |e| {
            e["type"] == "state" && e["state"] == state
        })
    }

    /// Waits until `count` events match.
    pub fn wait_for_count(&self, what: &str, count: usize, matches: impl Fn(&Value) -> bool) {
        wait_until(what, || {
            self.events().iter().filter(|e| matches(e)).count() >= count
        });
    }

    pub fn events(&self) -> Vec<Value> {
        self.events.0.0.lock().unwrap().events.clone()
    }

    /// Closes the input, as Harness does to stop the helper, and waits for the run to end.
    pub fn stop(mut self) -> Result<(), String> {
        self.input.take();
        self.wait_until_finished()
    }

    pub fn wait_until_finished(&self) -> Result<(), String> {
        self.finished
            .recv_timeout(PATIENCE)
            .expect("the helper ended")
    }
}

/// The cookies Harness's sign-in window gives, made up.
pub fn made_up_cookies() -> Value {
    json!({"SID": "made-up-sid", "HSID": "h", "SSID": "s", "APISID": "a", "SAPISID": "made-up-sapisid", "OSID": "o"})
}

/// Links an account through the stand-in and gives the running helper.
pub fn linked_helper(google: &Arc<StandInGoogle>, folder: &TestFolder) -> RunningHelper {
    let mut helper = RunningHelper::start(google, folder, true);
    let answer = helper.ask(json!({"type": "sign_in", "cookies": made_up_cookies()}));
    assert_eq!(answer.get("error"), None, "{answer}");
    helper.wait_for("linked", |e| e["type"] == "linked");
    helper.wait_for_state("connected");
    helper
}

/// Waits until `condition` holds, checking every few milliseconds.
pub fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let until = Instant::now() + PATIENCE;
    while !condition() {
        assert!(Instant::now() < until, "still waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}
