//! The helper running against the stand-in, with Harness's side played by the test: commands go in through a pipe and
//! events are read back from a buffer.

use std::io::{PipeWriter, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::stand_in::StandIn;
use crate::api::Pace;
use crate::exchange::Output;
use crate::start::{Start, run};

/// Fast enough for tests.
const TEST_PACE: Pace = Pace {
    between_requests: Duration::ZERO,
    between_checks: Duration::from_millis(100),
    first_retry: Duration::from_millis(100),
    longest_retry: Duration::from_millis(400),
};

#[derive(Clone, Default)]
struct Written(Arc<Mutex<Vec<u8>>>);

impl Write for Written {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub struct Running {
    pub stand_in: Arc<StandIn>,
    pub folder: PathBuf,
    events: Written,
    input: Option<PipeWriter>,
    run: Option<JoinHandle<Result<(), String>>>,
}

pub fn new_folder() -> PathBuf {
    std::env::temp_dir().join(format!("harness-linkedin-{}", uuid::Uuid::new_v4()))
}

impl Running {
    /// Starts the helper in `folder`, with `link` when no account is linked.
    pub fn start(stand_in: Arc<StandIn>, folder: PathBuf, link: bool) -> Running {
        let events = Written::default();
        let (reader, input) = std::io::pipe().unwrap();
        let start = Start {
            folder: folder.clone(),
            link,
            http: Arc::new(crate::http::ureq_http::UreqHttp::new()),
            linkedin: stand_in.address.clone(),
            pace: TEST_PACE,
            output: Output::new(events.clone(), link),
        };
        let run = std::thread::spawn(move || run(start, std::io::BufReader::new(reader)));
        Running {
            stand_in,
            folder,
            events,
            input: Some(input),
            run: Some(run),
        }
    }

    /// The events written so far, leaving out a last line still being written.
    pub fn events(&self) -> Vec<Value> {
        let written = self.events.0.lock().unwrap().clone();
        let written = String::from_utf8_lossy(&written);
        let finished = &written[..written.rfind('\n').map_or(0, |end| end + 1)];
        finished
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    /// Waits up to 10 seconds for an event that `wanted` picks.
    pub fn wait_for(&self, what: &str, wanted: impl Fn(&Value) -> bool) -> Value {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(10) {
            if let Some(found) = self.events().into_iter().find(&wanted) {
                return found;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no {what} among {:#?}", self.events());
    }

    /// Sends `command` as request `request` and waits for its answer.
    pub fn ask(&mut self, request: i64, mut command: Value) -> Value {
        command["request"] = json!(request);
        writeln!(self.input.as_mut().unwrap(), "{command}").unwrap();
        self.wait_for("answer", |e| {
            e["type"] == "answer" && e["request"] == request
        })
    }

    /// Waits for the helper to end by itself.
    pub fn ended(&mut self) -> Result<(), String> {
        self.run.take().unwrap().join().unwrap()
    }

    /// Ends the helper as Harness does, by closing its input.
    pub fn close(mut self) {
        drop(self.input.take());
        self.ended().unwrap();
    }
}
