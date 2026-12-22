//! Follows every started command until it ends.

use super::*;
use std::time::Duration;

/// Commands that took less than this are not recorded: they cost too little to move to GitHub.
const SHORTEST_RECORDED_SECONDS: f64 = 5.0;
/// How long after a command's processes are gone its end is waited for. A cancelled command never gets one.
const WAIT_FOR_END_MS: i64 = 10_000;
/// How long a started command may show no process, as one that waits for the user's permission or was denied it.
const WAIT_FOR_PROCESS_MS: i64 = 60 * 60 * 1000;
/// How much later than its reported end a command must be seen running to count as moved to the background.
const BACKGROUND_AFTER_MS: i64 = 2000;

/// How long to wait between looks while a command runs, and while none does. A process's count of what it wrote goes
/// with it when it ends, and most of a compiler's processes live for less than a second.
const PAUSE_WHILE_RUNNING: Duration = Duration::from_millis(200);
const PAUSE: Duration = Duration::from_secs(1);

/// A command that ended. `usage` is None when no look caught it running; `passed` is None when nobody said.
#[derive(Debug, Clone, PartialEq)]
pub struct FinishedCommand {
    pub started: StartedCommand,
    /// The folder it last ran in, after any `cd` of its own.
    pub folder: PathBuf,
    pub seconds: f64,
    pub passed: Option<bool>,
    pub usage: Option<CommandUsage>,
}

pub struct Recorder {
    files: PathBuf,
    seen: HashMap<String, SeenCommand>,
}

/// A command whose first process was found, with what the looks at it gave.
struct SeenCommand {
    root: i32,
    first_ms: i64,
    last_ms: i64,
    folder: Option<PathBuf>,
    totals: ProcessTotals,
}

impl Recorder {
    /// A recorder of the commands whose files are in folder `files`.
    pub fn new(files: PathBuf) -> Recorder {
        Recorder { files, seen: HashMap::new() }
    }

    /// Takes one look at every started command, at `now_ms`, and gives those that ended since the last, removing
    /// their files.
    pub fn look(&mut self, processes: &dyn Processes, now_ms: i64) -> Vec<FinishedCommand> {
        let mut commands = run_files::read_all(&self.files);
        if commands.is_empty() {
            return vec![];
        }
        // Newest first, so a command run again finds its own process, not one denied earlier with the same text.
        commands.sort_by_key(|(_, started, _)| std::cmp::Reverse(started.started_ms));
        let running = RunningProcesses::new(processes);
        let mut finished = vec![];
        for (id, started, ended) in commands {
            if self.look_at(&id, &started, &running, now_ms) {
                continue;
            }
            let Some(outcome) = outcome(&started, ended.as_ref(), self.seen.get(&id), &running, now_ms) else { continue };
            run_files::remove(&self.files, &id);
            self.seen.remove(&id);
            finished.extend(outcome.filter(|f| f.seconds >= SHORTEST_RECORDED_SECONDS));
        }
        finished
    }

    /// How long to wait before the next look.
    pub fn pause(&self) -> Duration {
        if self.seen.is_empty() { PAUSE } else { PAUSE_WHILE_RUNNING }
    }

    /// Adds what command `id` uses now to its totals; whether it is running.
    fn look_at(&mut self, id: &str, started: &StartedCommand, running: &RunningProcesses, now_ms: i64) -> bool {
        if !self.seen.contains_key(id) {
            let taken: HashSet<i32> = self.seen.values().map(|s| s.root).collect();
            let Some(root) = running.root_of(started, &taken) else { return false };
            let seen = SeenCommand { root, first_ms: now_ms, last_ms: now_ms, folder: None, totals: ProcessTotals::default() };
            self.seen.insert(id.to_string(), seen);
        }
        let Some(seen) = self.seen.get_mut(id).filter(|s| running.is_running(s.root)) else { return false };
        seen.last_ms = now_ms;
        seen.folder = running.processes.current_folder(seen.root).or(seen.folder.take());
        seen.totals.add(&running.usage_under(seen.root));
        true
    }
}

/// How a command that is not running went: None while its process or its end may still come, Some(None) when it never
/// ran.
fn outcome(
    started: &StartedCommand,
    ended: Option<&EndedCommand>,
    seen: Option<&SeenCommand>,
    running: &RunningProcesses,
    now_ms: i64,
) -> Option<Option<FinishedCommand>> {
    let observed = |s: &SeenCommand| (s.last_ms - s.first_ms) as f64 / 1000.0;
    let (seconds, passed) = match (ended, seen) {
        (Some(end), Some(seen)) if seen.last_ms > end.ended_ms + BACKGROUND_AFTER_MS => (observed(seen), None),
        (Some(end), _) => (end.seconds.unwrap_or((end.ended_ms - started.started_ms) as f64 / 1000.0), end.passed),
        (None, Some(seen)) if now_ms - seen.last_ms >= WAIT_FOR_END_MS => (observed(seen), None),
        (None, Some(_)) => return None,
        (None, None) => {
            let (RootProcess::Id(starter) | RootProcess::ChildOf { parent: starter }) = started.root;
            let may_start = running.is_running(starter) && now_ms - started.started_ms < WAIT_FOR_PROCESS_MS;
            return (!may_start).then_some(None);
        }
    };
    let folder = seen.and_then(|s| s.folder.clone()).unwrap_or_else(|| PathBuf::from(&started.folder));
    Some(Some(FinishedCommand { started: started.clone(), folder, seconds, passed, usage: seen.map(|s| s.totals.usage()) }))
}

/// The processes running at one look.
struct RunningProcesses<'a> {
    processes: &'a dyn Processes,
    ids: HashSet<i32>,
    children: HashMap<i32, Vec<i32>>,
}

impl RunningProcesses<'_> {
    fn new(processes: &dyn Processes) -> RunningProcesses<'_> {
        let (mut ids, mut children) = (HashSet::new(), HashMap::<i32, Vec<i32>>::new());
        for process in processes.list() {
            ids.insert(process.id);
            children.entry(process.parent).or_default().push(process.id);
        }
        RunningProcesses { processes, ids, children }
    }

    fn is_running(&self, id: i32) -> bool {
        self.ids.contains(&id)
    }

    fn children_of(&self, id: i32) -> &[i32] {
        self.children.get(&id).map_or(&[], Vec::as_slice)
    }

    /// The first process of `started`, not one in `taken`, which are other commands'.
    fn root_of(&self, started: &StartedCommand, taken: &HashSet<i32>) -> Option<i32> {
        match started.root {
            RootProcess::Id(id) => self.is_running(id).then_some(id),
            RootProcess::ChildOf { parent } => {
                let command = letters_and_digits(&started.command);
                let holds_command = |id: &i32| self.processes.arguments(*id).is_some_and(|a| letters_and_digits(&a).contains(&command));
                self.children_of(parent).iter().copied().filter(|id| !taken.contains(id)).find(holds_command)
            }
        }
    }

    /// What process `root` and every process below it use.
    fn usage_under(&self, root: i32) -> Vec<(i32, ProcessUsage)> {
        let mut ids = vec![root];
        let mut next = 0;
        while let Some(&id) = ids.get(next) {
            // The list is not read in one instant, so a reused id could make it loop.
            let new: Vec<i32> = self.children_of(id).iter().copied().filter(|c| !ids.contains(c)).collect();
            ids.extend(new);
            next += 1;
        }
        ids.into_iter().filter_map(|id| Some((id, self.processes.usage(id)?))).collect()
    }
}

/// `text` without its quotes, backslashes and spaces, which the agent changes when it hands a command to the shell.
fn letters_and_digits(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}
