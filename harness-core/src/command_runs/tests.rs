use std::cell::RefCell;

use super::*;
use serde_json::json;

const AGENT: i32 = 100;

/// The processes one look sees: id, parent, arguments and usage.
#[derive(Default)]
struct FakeProcesses(RefCell<Vec<(i32, i32, String, ProcessUsage)>>);

impl FakeProcesses {
    fn set(&self, processes: &[(i32, i32, &str, f64, u64)]) {
        let usage = |seconds, bytes| ProcessUsage {
            processor_seconds: seconds,
            memory_bytes: bytes,
            written_bytes: bytes,
        };
        let agent = [(AGENT, 0, "claude", 0.0, 0)];
        *self.0.borrow_mut() = agent
            .iter()
            .chain(processes)
            .map(|(id, parent, a, s, b)| (*id, *parent, a.to_string(), usage(*s, *b)))
            .collect();
    }

    fn find<T>(&self, id: i32, read: impl Fn(&(i32, i32, String, ProcessUsage)) -> T) -> Option<T> {
        self.0.borrow().iter().find(|p| p.0 == id).map(read)
    }
}

impl Processes for FakeProcesses {
    fn list(&self) -> Vec<ProcessEntry> {
        self.0
            .borrow()
            .iter()
            .map(|p| ProcessEntry {
                id: p.0,
                parent: p.1,
                name: String::new(),
            })
            .collect()
    }

    fn arguments(&self, id: i32) -> Option<String> {
        self.find(id, |p| p.2.clone())
    }

    fn usage(&self, id: i32) -> Option<ProcessUsage> {
        self.find(id, |p| p.3)
    }

    fn current_folder(&self, id: i32) -> Option<PathBuf> {
        self.find(id, |_| PathBuf::from("/tree/app"))
    }
}

fn files(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "harness-command-runs-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn start(files: &Path, id: &str, command: &str, started_ms: i64) {
    let root = RootProcess::ChildOf { parent: AGENT };
    let start = StartedCommand {
        command: command.into(),
        folder: "/tree".into(),
        session: None,
        started_ms,
        root,
        waited_seconds: None,
    };
    write_start(files, id, &start);
}

fn end(files: &Path, id: &str, ended_ms: i64, seconds: f64) {
    write_end(
        files,
        id,
        &EndedCommand {
            ended_ms,
            seconds: Some(seconds),
            passed: Some(true),
        },
    );
}

fn is_empty(files: &Path) -> bool {
    std::fs::read_dir(files).unwrap().next().is_none()
}

#[test]
fn a_finished_command_has_the_cost_of_every_process_it_ran() {
    let (files, processes) = (files("cost"), FakeProcesses::default());
    let mut recorder = Recorder::new(files.clone());
    start(&files, "a", "cd app && cargo test 'x y'", 0);
    let shell = "zsh -c eval 'cd app && cargo test '\\''x y'\\'''";
    processes.set(&[
        (1, AGENT, shell, 0.0, 1),
        (2, 1, "cargo", 2.0, 10),
        (3, 2, "rustc", 30.0, 500),
        (9, AGENT, "zsh -c ls", 7.0, 7),
    ]);
    assert_eq!(recorder.pause().as_millis(), 1000);
    assert_eq!(recorder.look(&processes, 1000), []);
    assert_eq!(recorder.pause().as_millis(), 200);
    // rustc ended: its time went to cargo, what it wrote is only in the last look.
    processes.set(&[(1, AGENT, shell, 0.0, 1), (2, 1, "cargo", 40.0, 20)]);
    assert_eq!(recorder.look(&processes, 2000), []);
    processes.set(&[]);
    end(&files, "a", 8500, 8.5);
    let finished = recorder.look(&processes, 9000);
    let usage = CommandUsage {
        processor_seconds: 40.0,
        peak_memory_bytes: 511,
        written_bytes: 521,
    };
    assert_eq!(
        (
            finished.len(),
            finished[0].usage,
            finished[0].seconds,
            finished[0].passed
        ),
        (1, Some(usage), 8.5, Some(true))
    );
    assert_eq!(finished[0].folder, PathBuf::from("/tree/app"));
    assert!(is_empty(&files));
}

#[test]
fn a_command_moved_to_the_background_is_followed_until_its_processes_end() {
    let (files, processes) = (files("background"), FakeProcesses::default());
    let mut recorder = Recorder::new(files.clone());
    start(&files, "a", "npm test", 0);
    end(&files, "a", 100, 0.1);
    processes.set(&[(1, AGENT, "zsh -c npm test", 0.0, 0)]);
    assert_eq!(recorder.look(&processes, 1000), []);
    assert_eq!(recorder.look(&processes, 61_000), []);
    processes.set(&[]);
    let finished = recorder.look(&processes, 62_000);
    assert_eq!((finished[0].seconds, finished[0].passed), (60.0, None));
}

#[test]
fn a_cancelled_command_ends_ten_seconds_after_its_processes() {
    let (files, processes) = (files("cancelled"), FakeProcesses::default());
    let mut recorder = Recorder::new(files.clone());
    start(&files, "a", "npm test", 0);
    processes.set(&[(1, AGENT, "zsh -c npm test", 0.0, 0)]);
    recorder.look(&processes, 1000);
    recorder.look(&processes, 21_000);
    processes.set(&[]);
    assert_eq!(recorder.look(&processes, 30_000), []);
    let finished = recorder.look(&processes, 31_000);
    assert_eq!((finished[0].seconds, finished[0].passed), (20.0, None));
}

#[test]
fn a_command_denied_and_then_run_again_is_recorded_once() {
    let (files, processes) = (files("denied"), FakeProcesses::default());
    let mut recorder = Recorder::new(files.clone());
    start(&files, "denied", "npm test", 0);
    start(&files, "allowed", "npm test", 5000);
    processes.set(&[(1, AGENT, "zsh -c npm test", 3.0, 0)]);
    recorder.look(&processes, 6000);
    end(&files, "allowed", 16_000, 11.0);
    processes.set(&[]);
    let finished = recorder.look(&processes, 16_500);
    assert_eq!(
        finished
            .iter()
            .map(|f| (f.started.started_ms, f.seconds))
            .collect::<Vec<_>>(),
        [(5000, 11.0)]
    );
    // The denied one waits for a process for an hour, then its file goes.
    assert!(!is_empty(&files));
    assert_eq!(recorder.look(&processes, 3_600_000), []);
    assert!(is_empty(&files));
}

#[test]
fn a_short_command_is_not_recorded() {
    let (files, processes) = (files("short"), FakeProcesses::default());
    processes.set(&[]);
    start(&files, "a", "ls", 0);
    end(&files, "a", 300, 0.3);
    assert_eq!(Recorder::new(files.clone()).look(&processes, 1000), []);
    assert!(is_empty(&files));
}

#[test]
fn the_hooks_record_a_commands_start_and_how_it_ended() {
    let files = files("hooks");
    let input = json!({ "tool_use_id": "toolu_1", "session_id": "s", "cwd": "/tree", "tool_input": { "command": "npm test" } });
    record_command_start(&files, &input, 5);
    let ends = [
        (
            json!({ "hook_event_name": "PostToolUse", "duration_ms": 1500 }),
            Some(1.5),
            Some(true),
        ),
        (
            json!({ "hook_event_name": "PostToolUseFailure" }),
            None,
            Some(false),
        ),
        (
            json!({ "hook_event_name": "PostToolUseFailure", "is_interrupt": true }),
            None,
            None,
        ),
    ];
    for (mut data, seconds, passed) in ends {
        data["tool_use_id"] = json!("toolu_1");
        record_command_end(&files, &data, 9);
        let (id, started, ended) = run_files::read_all(&files).remove(0);
        assert_eq!(
            (
                id.as_str(),
                started.command.as_str(),
                started.folder.as_str(),
                started.started_ms
            ),
            ("toolu_1", "npm test", "/tree", 5)
        );
        assert_eq!(
            ended,
            Some(EndedCommand {
                ended_ms: 9,
                seconds,
                passed
            })
        );
    }
}

#[test]
fn an_id_that_could_leave_the_folder_is_not_written() {
    let files = files("id");
    start(&files, "../a", "ls", 0);
    assert!(!files.exists());
}

/// The real processes of a shell that uses the processor in a child, writes 50 MB and changes folder.
#[cfg(target_os = "macos")]
#[test]
fn the_system_gives_a_real_commands_arguments_folder_and_usage() {
    let files = files("system");
    std::fs::create_dir_all(&files).unwrap();
    let written = files.join("written");
    let script = format!(
        "cd / && perl -e 'my $n = 0; while (times < 0.5) {{ $n++ }}'; perl -e 'open F, \">\", $ARGV[0]; print F \"x\" x 50_000_000; close F; sleep 20' '{}'",
        written.display()
    );
    let mut child = std::process::Command::new("sh")
        .args(["-c", &script])
        .spawn()
        .unwrap();
    let root = child.id() as i32;
    let mut totals = ProcessTotals::default();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while (totals.usage().written_bytes < 50_000_000 || totals.usage().processor_seconds < 0.5)
        && std::time::Instant::now() < deadline
    {
        let look = SystemProcesses
            .list()
            .into_iter()
            .filter(|p| p.id == root || p.parent == root);
        totals.add(
            &look
                .filter_map(|p| Some((p.id, SystemProcesses.usage(p.id)?)))
                .collect::<Vec<_>>(),
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let (arguments, folder, entry) = (
        SystemProcesses.arguments(root),
        SystemProcesses.current_folder(root),
        process_entry(root),
    );
    let _ = std::process::Command::new("pkill")
        .args(["-P", &root.to_string()])
        .status();
    let _ = child.kill();
    child.wait().unwrap();
    std::fs::remove_dir_all(&files).unwrap();
    let usage = totals.usage();
    assert!(
        (0.5..5.0).contains(&usage.processor_seconds)
            && usage.written_bytes >= 50_000_000
            && usage.peak_memory_bytes > 1_000_000,
        "{usage:?}"
    );
    assert!(arguments.unwrap().starts_with("sh -c cd / && perl"));
    assert_eq!(folder, Some(PathBuf::from("/")));
    // macOS's `sh` is bash.
    let entry = entry.unwrap();
    assert!(
        entry.parent == std::process::id() as i32 && ["sh", "bash"].contains(&entry.name.as_str()),
        "{entry:?}"
    );
}
