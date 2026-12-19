//! The background tasks a session left running.

use super::*;

/// How long after it starts a background task stops counting as open: the longest Claude Code lets one run, so a task
/// lost when Claude Code crashed cannot keep its session at work for ever.
pub(super) const BACKGROUND_LIMIT: f64 = 2.0 * 60.0 * 60.0;

/// The background tasks one transcript started that have not ended, read a little further at each poll. A server the
/// agent started with `harness server` is no background task: it runs apart from the session (servers.rs).
#[derive(Default)]
pub(super) struct BackgroundTasks {
    offset: u64,
    /// Task id to the unix time it started.
    open: HashMap<String, f64>,
}

impl BackgroundTasks {
    /// Starts or ends the background tasks record `v` starts or ends.
    pub(super) fn note_record(&mut self, v: &Value) {
        let started = v["toolUseResult"]["backgroundTaskId"].as_str();
        if let Some((id, start)) = started.zip(v["timestamp"].as_str().and_then(unix_secs)) {
            self.open.insert(id.to_string(), start);
        }
        for id in ended_task_ids(v) {
            self.open.remove(&id);
        }
    }

    /// Whether a task that started less than `BACKGROUND_LIMIT` before `now` (unix seconds) is still open.
    pub(super) fn any_working(&self, now: f64) -> bool {
        self.open
            .values()
            .any(|start| now - start < BACKGROUND_LIMIT)
    }
}

impl LineScan for BackgroundTasks {
    fn offset(&mut self) -> &mut u64 {
        &mut self.offset
    }

    fn note(&mut self, text: &str) {
        // Transcripts run to tens of megabytes, so only lines that can start or end a task are parsed.
        let matters = ["\"backgroundTaskId\"", "<task-id>", "\"task_id\""]
            .iter()
            .any(|k| text.contains(k));
        if let Some(v) = matters.then(|| serde_json::from_str(text).ok()).flatten() {
            self.note_record(&v);
        }
    }
}

/// Scans by transcript path, so a poll reads only what was written since the last one.
pub(super) static BACKGROUND_SCANS: LazyLock<Mutex<HashMap<PathBuf, BackgroundTasks>>> =
    LazyLock::new(Mutex::default);

/// Of the background tasks the transcript at `path` started (`run_in_background`, or a command moved to the background
/// when it ran past its timeout), whether one that started less than `BACKGROUND_LIMIT` ago has not ended: work the
/// session waits on.
pub(super) fn read_background_tasks(path: &Path) -> bool {
    let mut scans = BACKGROUND_SCANS.lock().unwrap_or_else(|e| e.into_inner());
    let tasks = scans.entry(path.to_path_buf()).or_default();
    scan_new_lines(path, tasks);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64());
    tasks.any_working(now)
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
    text.split("<task-id>")
        .skip(1)
        .filter_map(|rest| rest.split_once("</task-id>"))
        .map(|(id, _)| id.to_string())
        .collect()
}
