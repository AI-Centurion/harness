//! The background tasks a session left running.

use std::collections::VecDeque;

use super::*;

/// How long after it starts a background task stops counting as open: the longest Claude Code lets one run, so a task
/// lost when Claude Code crashed cannot keep its session at work for ever.
pub(super) const BACKGROUND_LIMIT: f64 = 2.0 * 60.0 * 60.0;

/// How many of the latest Bash calls are kept to name the task one of them starts. A call's result follows it within
/// its turn, at most a timeout later, so only the last few matter.
const KEPT_BASH_CALLS: usize = 200;

/// A command the agent left running in the background, as the list above its transcript shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BackgroundCommand {
    pub task_id: String,
    /// The Bash call's description, or a fallback label when the call was not found.
    pub description: String,
    /// The command line; None when the call was not found.
    pub command: Option<String>,
    /// When it started, as the transcript's ISO time.
    pub started_at: String,
}

/// An open background task: its command, its start in unix seconds and the file its output goes to.
pub(super) struct OpenTask {
    pub(super) command: BackgroundCommand,
    start: f64,
    pub(super) output_path: Option<PathBuf>,
}

/// A Bash call's description and command line.
struct BashCall {
    description: Option<String>,
    command: Option<String>,
}

/// The background tasks one transcript started that have not ended, read a little further at each poll. A server the
/// agent started with `harness server` is no background task: it runs apart from the session (servers.rs).
#[derive(Default)]
pub(super) struct BackgroundTasks {
    offset: u64,
    /// Task id to the task.
    open: HashMap<String, OpenTask>,
    /// The latest Bash calls by tool use id, oldest first.
    bash_calls: VecDeque<(String, BashCall)>,
}

impl BackgroundTasks {
    /// Keeps the Bash calls record `v` makes, and starts or ends the background tasks it starts or ends.
    pub(super) fn note_record(&mut self, v: &Value) {
        self.note_bash_calls(v);
        let started = v["toolUseResult"]["backgroundTaskId"].as_str();
        if let Some((id, time)) = started.zip(v["timestamp"].as_str()) {
            if let Some(start) = unix_secs(time) {
                let task = self.open_task(v, id, time, start);
                self.open.insert(id.to_string(), task);
            }
        }
        for id in ended_task_ids(v) {
            self.open.remove(&id);
        }
    }

    fn note_bash_calls(&mut self, v: &Value) {
        let calls = v["message"]["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "tool_use" && c["name"] == "Bash");
        for call in calls {
            let Some(id) = call["id"].as_str() else { continue };
            let text = |key: &str| call["input"][key].as_str().map(String::from);
            self.bash_calls.push_back((id.to_string(), BashCall { description: text("description"), command: text("command") }));
            if self.bash_calls.len() > KEPT_BASH_CALLS {
                self.bash_calls.pop_front();
            }
        }
    }

    /// Task `id`, started at `time` (`start` in unix seconds) by the Bash call whose result is record `v`. The call
    /// names it whether it asked for the background or was moved there when it ran past its timeout.
    fn open_task(&self, v: &Value, id: &str, time: &str, start: f64) -> OpenTask {
        let results = v["message"]["content"].as_array().into_iter().flatten();
        let call_ids: Vec<&str> = results.filter_map(|c| c["tool_use_id"].as_str()).collect();
        let call = self.bash_calls.iter().rev().find(|(call_id, _)| call_ids.contains(&call_id.as_str())).map(|(_, call)| call);
        let command = call.and_then(|c| c.command.clone());
        let description = call.and_then(|c| c.description.clone()).or_else(|| command.clone()).unwrap_or_else(|| "A command in the background".into());
        OpenTask {
            command: BackgroundCommand { task_id: id.to_string(), description, command, started_at: time.to_string() },
            start,
            output_path: v["toolUseResult"]["backgroundOutputPath"].as_str().map(PathBuf::from),
        }
    }

    /// The tasks that started less than `BACKGROUND_LIMIT` before `now` (unix seconds) and have not ended, oldest first.
    pub(super) fn open_tasks(&self, now: f64) -> Vec<&OpenTask> {
        let mut open: Vec<&OpenTask> = self.open.values().filter(|t| now - t.start < BACKGROUND_LIMIT).collect();
        open.sort_by(|a, b| a.start.total_cmp(&b.start));
        open
    }

    /// Whether one of `open_tasks(now)` is there.
    pub(super) fn any_working(&self, now: f64) -> bool {
        !self.open_tasks(now).is_empty()
    }
}

impl LineScan for BackgroundTasks {
    fn offset(&mut self) -> &mut u64 {
        &mut self.offset
    }

    fn note(&mut self, text: &str) {
        // Transcripts run to tens of megabytes, so only lines that can start, name or end a task are parsed.
        let matters = ["\"backgroundTaskId\"", "<task-id>", "\"task_id\"", "\"name\":\"Bash\""].iter().any(|k| text.contains(k));
        if let Some(v) = matters.then(|| serde_json::from_str(text).ok()).flatten() {
            self.note_record(&v);
        }
    }
}

/// Scans by transcript path, so a poll reads only what was written since the last one.
pub(super) static BACKGROUND_SCANS: LazyLock<Mutex<HashMap<PathBuf, BackgroundTasks>>> = LazyLock::new(Mutex::default);

/// Brings the scan of the transcript at `path` up to date and gives `read` it and the time now in unix seconds.
pub(super) fn with_background_scan<T>(path: &Path, read: impl FnOnce(&BackgroundTasks, f64) -> T) -> T {
    let mut scans = BACKGROUND_SCANS.lock().unwrap_or_else(|e| e.into_inner());
    let tasks = scans.entry(path.to_path_buf()).or_default();
    scan_new_lines(path, tasks);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    read(tasks, now)
}

/// Of the background tasks the transcript at `path` started (`run_in_background`, or a command moved to the background
/// when it ran past its timeout), whether one that started less than `BACKGROUND_LIMIT` ago has not ended: work the
/// session waits on.
pub fn read_background_tasks(path: &Path) -> bool {
    with_background_scan(path, BackgroundTasks::any_working)
}

/// The ids of the background tasks record `v` says have ended: Claude Code's task notification, written as a user
/// record when the session is idle and as a queued command when it is mid-turn, or a TaskStop call's result.
pub(super) fn ended_task_ids(v: &Value) -> Vec<String> {
    let notice = if v["type"] == "user" && v["origin"]["kind"] == "task-notification" {
        &v["message"]["content"]
    } else if v["type"] == "attachment" && v["attachment"]["type"] == "queued_command" {
        &v["attachment"]["prompt"]
    } else {
        &Value::Null
    };
    let mut ids: Vec<String> = read_texts(notice).flat_map(find_task_ids).collect();
    ids.extend(v["toolUseResult"]["task_id"].as_str().map(String::from));
    ids
}

/// Each `ID` in `<task-id>ID</task-id>` in `text`.
pub(super) fn find_task_ids(text: &str) -> Vec<String> {
    text.split("<task-id>").skip(1).filter_map(|rest| rest.split_once("</task-id>")).map(|(id, _)| id.to_string()).collect()
}
