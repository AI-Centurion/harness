//! Hands each step of a check to the app's record of what commands cost this Mac (command_runs.rs), as one agent's
//! `harness-command check` runs several commands at once.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::Outcome;
use crate::command_runs::{write_end, write_start, EndedCommand, RootProcess, StartedCommand};
use crate::usage::now_ms;

/// Where the steps' records go, and how long this check waited for its turn.
pub struct StepRecords {
    pub files: PathBuf,
    pub waited: Duration,
}

impl StepRecords {
    /// Records that `command` started as process `process`; gives the record's id.
    pub(super) fn start(&self, command: &str, process: u32) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        let start = StartedCommand {
            command: command.to_string(),
            folder: std::env::current_dir()
                .unwrap_or_else(|_| Path::new("").into())
                .to_string_lossy()
                .into_owned(),
            session: std::env::var("CLAUDE_CODE_SESSION_ID").ok(),
            started_ms: now_ms(),
            root: RootProcess::Id(process as i32),
            waited_seconds: Some(self.waited.as_secs_f64()),
        };
        write_start(&self.files, &id, &start);
        id
    }

    pub(super) fn end(&self, id: &str, outcome: &Outcome) {
        write_end(
            &self.files,
            id,
            &EndedCommand {
                ended_ms: now_ms(),
                seconds: Some(outcome.seconds),
                passed: Some(outcome.passed),
            },
        );
    }
}
