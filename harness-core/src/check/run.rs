//! Runs `check`'s commands with `sh -c` in the current folder and gives how each went.

use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Instant;

use super::Step;

/// How a step went: its command, whether it passed, how long it took and what it printed.
pub struct Outcome {
    pub command: String,
    pub passed: bool,
    pub seconds: f64,
    pub output: String,
}

/// Runs every step at once, one thread each, and gives their outcomes in the order they finished.
pub fn run_parallel(steps: &[Step], path: &str) -> Vec<Outcome> {
    let (sender, receiver) = mpsc::channel();
    std::thread::scope(|scope| {
        for step in steps {
            let sender = sender.clone();
            scope.spawn(move || sender.send(run_step(&step.command, path)));
        }
        drop(sender);
        receiver.iter().collect()
    })
}

/// Runs `command` with `sh -c` in the current folder with `path` as its PATH, its stdout and stderr together.
pub fn run_step(command: &str, path: &str) -> Outcome {
    let start = Instant::now();
    let result = Command::new("sh")
        .arg("-c")
        .arg(format!("exec 2>&1\n{command}"))
        .env("PATH", path)
        .stdin(Stdio::null())
        .output();
    let (passed, output) = match result {
        Ok(out) => (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        ),
        Err(e) => (false, format!("Could not start sh: {e}")),
    };
    Outcome {
        command: command.to_string(),
        passed,
        seconds: start.elapsed().as_secs_f64(),
        output,
    }
}
