//! Runs `check`'s commands with `sh -c` in the current folder and gives how each went.

use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Instant;

use super::{Step, StepRecords};

/// How a step went: its command, whether it passed, how long it took and what it printed.
pub struct Outcome {
    pub command: String,
    pub passed: bool,
    pub seconds: f64,
    pub output: String,
}

/// Runs every step at once, one thread each, and hands each outcome to `finished` as soon as its step ends.
pub fn run_parallel(
    steps: &[Step],
    path: &str,
    records: &StepRecords,
    mut finished: impl FnMut(&Outcome),
) {
    let (sender, receiver) = mpsc::channel();
    std::thread::scope(|scope| {
        for step in steps {
            let sender = sender.clone();
            scope.spawn(move || sender.send(run_step(&step.command, path, records)));
        }
        drop(sender);
        receiver.iter().for_each(|outcome| finished(&outcome));
    });
}

/// Runs `command` with `sh -c` in the current folder with `path` as its PATH, its stdout and stderr together, and
/// records it in `records`.
pub fn run_step(command: &str, path: &str, records: &StepRecords) -> Outcome {
    let start = Instant::now();
    let child = Command::new("sh")
        .arg("-c")
        .arg(format!("exec 2>&1\n{command}"))
        .env("PATH", path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let record = child.as_ref().ok().map(|c| records.start(command, c.id()));
    let (passed, output) = match child.and_then(|c| c.wait_with_output()) {
        Ok(out) => (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        ),
        Err(e) => (false, format!("Could not run sh: {e}")),
    };
    let outcome = Outcome {
        command: command.to_string(),
        passed,
        seconds: start.elapsed().as_secs_f64(),
        output,
    };
    if let Some(id) = record {
        records.end(&id, &outcome);
    }
    outcome
}
