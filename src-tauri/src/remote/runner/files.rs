//! The files of one run, which is all a runner can reach. It adds to four of its task's: Claude's output and errors,
//! its session file and its report, and it may send the copies of its session's first request. It is sent the inbox,
//! the images the inbox names, and the session file it resumes.

use std::collections::{HashMap, VecDeque};
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use harness_core::proxy::capture_paths;
use serde_json::json;

use super::*;
use super::images;
use crate::agent::{self, RemoteRun};

/// The most of a file one message carries.
pub(super) const CHUNK: usize = 60_000;

/// The largest copy of a first request this Mac saves, as it came in or as it was sent on.
pub(super) const MOST_PROMPT_COPY: usize = 4 * 1024 * 1024;

/// How much of the files sent to the runner it has.
#[derive(Default, serde::Deserialize)]
#[serde(default)]
pub(super) struct Held {
    pub(super) inbox: u64,
    pub(super) transcript: u64,
    /// Each image's file name, and how much of it.
    pub(super) images: HashMap<String, u64>,
    /// How far into the inbox the lines have been read for images; the inbox is sent no further than this.
    #[serde(skip)]
    pub(super) scanned: u64,
    /// The images the lines read so far name, still to be sent.
    #[serde(skip)]
    pub(super) waiting: VecDeque<String>,
}

pub(super) struct RunFiles {
    /// The agent's, as the queue item names it.
    pub(super) handle: String,
    pub(super) folder: PathBuf,
    pub(super) run: RemoteRun,
}

impl RunFiles {
    pub(super) fn of(run_id: &str) -> Option<Self> {
        let (handle, folder, run) = agent::remote_agents().into_iter().find(|(_, _, run)| run.id == run_id && !run.ended)?;
        Some(RunFiles { handle, folder, run })
    }

    /// Whether the task is no longer on this run: stopped, reported, or started again.
    pub(super) fn ended(&self) -> bool {
        agent::remote_run(&self.handle).is_none_or(|run| run.ended || run.id != self.run.id)
    }

    pub(super) fn launch(&self) -> Vec<u8> {
        self.run.launch.to_string().into_bytes()
    }

    /// Where the runner's file `name` goes on this Mac, and where the runner's first byte of it goes there.
    fn written(&self, name: &str) -> Option<(PathBuf, u64)> {
        match name {
            "outbox" => Some((self.folder.join("outbox.jsonl"), self.run.outbox_start)),
            "errors" => Some((self.folder.join("stderr.log"), self.run.errors_start)),
            // The runner's session file starts as a copy of this Mac's, so their offsets agree.
            "transcript" => Some((self.run.transcript.clone(), 0)),
            _ => None,
        }
    }

    /// How much of each file the runner writes this Mac has, and whether it has the copies of the first request. A
    /// runner sends the copies only when this says false: one from an earlier version, which says nothing, gets none.
    pub(super) fn held(&self) -> serde_json::Value {
        let held = |name| self.written(name).map(|(path, start)| length(&path).saturating_sub(start));
        json!({ "outbox": held("outbox"), "errors": held("errors"), "transcript": held("transcript"), "prompt": self.has_prompt() })
    }

    /// Whether this Mac has the copies of the run's first request, or takes none, as for a run of an earlier version.
    fn has_prompt(&self) -> bool {
        let session = self.run.launch["session"].as_str().unwrap_or_default();
        self.run.prompt_captures.as_os_str().is_empty() || session.is_empty() || capture_paths(&self.run.prompt_captures, session).1.exists()
    }

    /// Acts on a message from the runner. An error for anything but more of one of its files, from where this Mac's
    /// copy ends, its whole report, or the copies of its first request.
    pub(super) fn take(&self, msg: &Msg) -> Result<(), &'static str> {
        if self.ended() {
            return Err("A runner may only add to its task's files.");
        }
        match msg.header["op"].as_str() {
            Some("append") => self.append(msg),
            Some("prompt") => self.save_prompt(msg),
            _ => Err("A runner may only add to its task's files."),
        }
    }

    /// Saves the runner's copies of its session's first request, as its proxy got it and sent it on, where this Mac's
    /// proxy keeps its own: the body holds the first `before` bytes, then the second. Only for the run's own session,
    /// and each copy at most MOST_PROMPT_COPY.
    fn save_prompt(&self, msg: &Msg) -> Result<(), &'static str> {
        let session = self.run.launch["session"].as_str().filter(|s| !s.is_empty() && msg.header["session"].as_str() == Some(s));
        let session = session.filter(|_| !self.run.prompt_captures.as_os_str().is_empty()).ok_or("That is not this run's session.")?;
        let before = msg.header["before"].as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| *n <= msg.body.len()).ok_or("The copies are not split.")?;
        if before > MOST_PROMPT_COPY || msg.body.len() - before > MOST_PROMPT_COPY {
            return Err("A copy of the first request was too large.");
        }
        let (body_in, body_out) = msg.body.split_at(before);
        harness_core::proxy::save_capture(&self.run.prompt_captures, session, body_in, body_out);
        Ok(())
    }

    /// Adds more of one of the runner's files, from where this Mac's copy ends, or saves its whole report.
    fn append(&self, msg: &Msg) -> Result<(), &'static str> {
        let name = msg.header["file"].as_str().unwrap_or_default();
        if name == "report" {
            return save_whole(&self.run.report, &msg.body).map_err(|_| "The report could not be saved.");
        }
        let (path, start) = self.written(name).ok_or("A runner may only add to its task's files.")?;
        let at = msg.header["at"].as_u64().ok_or("The message names no place in the file.")?;
        if start.checked_add(at) != Some(length(&path)) {
            return Err("That does not follow what this Mac holds.");
        }
        append_to(&path, &msg.body).map_err(|_| "The file could not be written.")
    }

    /// The next message for the runner, past what `has` says it has; `has` then counts it. The images a line of the
    /// inbox names go before the line.
    pub(super) fn unsent(&self, has: &mut Held) -> Option<Msg> {
        let inbox = self.folder.join("inbox.jsonl");
        let resumed = self.run.transcript_start;
        let next = |name: &str, path: &Path, at: &mut u64, end: u64| {
            let bytes = read_from(path, *at, end.saturating_sub(*at).min(CHUNK as u64))?;
            let msg = Msg::new(json!({ "op": "append", "file": name, "at": *at }), bytes);
            *at += msg.body.len() as u64;
            Some(msg)
        };
        if let Some(msg) = next("transcript", &self.run.transcript, &mut has.transcript, resumed) {
            return Some(msg);
        }
        let attachments = self.attachments();
        loop {
            if let Some(msg) = attachments.as_ref().and_then(|(folder, _)| images::next(folder, has)) {
                return Some(msg);
            }
            if has.inbox < has.scanned {
                let end = has.scanned;
                return next("inbox", &inbox, &mut has.inbox, end);
            }
            let line = read_line(&inbox, has.scanned)?;
            has.scanned += line.len() as u64;
            if let Some((_, written)) = &attachments {
                has.waiting.extend(images::named(&String::from_utf8_lossy(&line), written));
            }
        }
    }

    /// This Mac's attachments folder, as the run was started with it, and its path as JSON writes it. None for a run
    /// started by a version of Harness that sent no images.
    fn attachments(&self) -> Option<(PathBuf, String)> {
        let folder = self.run.launch["attachments"].as_str()?;
        let written = serde_json::to_string(folder).ok()?;
        Some((PathBuf::from(folder), written[1..written.len() - 1].to_string()))
    }
}

fn length(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |m| m.len())
}

/// The whole line of the file that starts at `at`, with its line break; None until all of it is there.
fn read_line(path: &Path, at: u64) -> Option<Vec<u8>> {
    let mut file = std::fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut line = Vec::new();
    BufReader::new(file).read_until(b'\n', &mut line).ok()?;
    line.ends_with(b"\n").then_some(line)
}

/// Up to `most` bytes of the file from `at`; None when there are none.
pub(super) fn read_from(path: &Path, at: u64, most: u64) -> Option<Vec<u8>> {
    let mut file = std::fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes).ok()?;
    (!bytes.is_empty()).then_some(bytes)
}

fn append_to(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().unwrap_or(path))?;
    OpenOptions::new().create(true).append(true).open(path)?.write_all(bytes)
}

/// Writes the file under another name first, so it is never read half written.
fn save_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().unwrap_or(path))?;
    let part = path.with_extension("part");
    std::fs::write(&part, bytes)?;
    std::fs::rename(part, path)
}
