//! Adding up the memory of processes by app.

use super::*;

const BRAVE: &str = "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser";
const BRAVE_HELPER: &str = "/Applications/Brave Browser.app/Contents/Frameworks/Brave Browser Framework.framework/Helpers/Brave Browser Helper (Renderer).app/Contents/MacOS/Brave Browser Helper (Renderer)";

/// A process's id, parent, name, program and memory; None for memory the system refuses to give.
type ProcessWithMemory = (i32, i32, &'static str, Option<&'static str>, Option<u64>);

struct ProcessesWithMemory(Vec<ProcessWithMemory>);

impl ProcessesWithMemory {
    fn find(&self, id: i32) -> Option<&ProcessWithMemory> {
        self.0.iter().find(|p| p.0 == id)
    }
}

impl Processes for ProcessesWithMemory {
    fn list(&self) -> Vec<ProcessEntry> {
        self.0.iter().map(|p| ProcessEntry { id: p.0, parent: p.1, name: p.2.into() }).collect()
    }

    fn program(&self, id: i32) -> Option<PathBuf> {
        self.find(id)?.3.map(PathBuf::from)
    }

    fn arguments(&self, _id: i32) -> Option<String> {
        panic!("arguments may hold secrets, so they are not read")
    }

    fn usage(&self, id: i32) -> Option<ProcessUsage> {
        Some(ProcessUsage { processor_seconds: 0.0, memory_bytes: self.find(id)?.4?, written_bytes: 0 })
    }

    fn current_folder(&self, _id: i32) -> Option<PathBuf> {
        None
    }
}

fn users(found: &MemoryUse) -> Vec<(&str, u64)> {
    found.largest.iter().map(|u| (u.name.as_str(), u.bytes)).collect()
}

#[test]
fn an_apps_helpers_count_as_the_app_largest_first() {
    let processes = ProcessesWithMemory(vec![
        (2, 1, "Slack", Some("/Applications/Slack.app/Contents/MacOS/Slack"), Some(50)),
        (3, 1, "Brave Browser", Some(BRAVE), Some(30)),
        (4, 3, "Brave Browser He", Some(BRAVE_HELPER), Some(40)),
        // launchd may start a helper, which is then not below its app.
        (5, 1, "Brave Browser He", Some(BRAVE_HELPER), Some(5)),
    ]);
    let found = memory_use(&processes, &HashMap::new());
    assert_eq!(users(&found), [("Brave Browser", 75), ("Slack", 50)]);
    assert_eq!(found.unread_processes, 0);
}

#[test]
fn a_program_outside_an_app_goes_by_its_whole_name() {
    let processes = ProcessesWithMemory(vec![
        (2, 1, "com.apple.WebKi", Some("/System/WebKit.framework/com.apple.WebKit.WebContent"), Some(30)),
        // Claude Code's program file is named after its version.
        (3, 1, "claude", Some("/Users/me/.local/share/claude/versions/2.1.0"), Some(20)),
        (4, 1, "ended", None, Some(10)),
    ]);
    assert_eq!(users(&memory_use(&processes, &HashMap::new())), [("com.apple.WebKit.WebContent", 30), ("claude", 20), ("ended", 10)]);
}

#[test]
fn everything_below_a_named_process_counts_once_under_its_name() {
    let processes = ProcessesWithMemory(vec![
        (2, 1, "harness", Some("/Applications/Harness.app/Contents/MacOS/harness"), Some(1)),
        (3, 2, "sh", Some("/bin/sh"), Some(2)),
        (4, 3, "claude", None, Some(20)),
        // A browser an agent opened is the agent's.
        (5, 4, "Brave Browser", Some(BRAVE), Some(200)),
        (6, 1, "sh", Some("/bin/sh"), Some(3)),
        (7, 6, "claude", None, Some(30)),
    ]);
    let names = HashMap::from([(3, "Harness workers"), (6, "Harness conversations")]);
    assert_eq!(users(&memory_use(&processes, &names)), [("Harness workers", 222), ("Harness conversations", 33), ("Harness", 1)]);
}

#[test]
fn processes_that_are_each_others_parent_do_not_hang_it() {
    let processes = ProcessesWithMemory(vec![(2, 3, "a", None, Some(2)), (3, 2, "b", None, Some(1))]);
    assert_eq!(users(&memory_use(&processes, &HashMap::new())), [("a", 2), ("b", 1)]);
}

#[test]
fn processes_the_system_refuses_are_counted_and_the_list_is_short() {
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let mut list: Vec<ProcessWithMemory> = names.iter().zip(1..).map(|(name, n)| (n + 10, 1, *name, None, Some(100 - n as u64))).collect();
    list.extend([(2, 1, "WindowServer", None, None), (3, 1, "loginwindow", None, None)]);
    let found = memory_use(&ProcessesWithMemory(list), &HashMap::new());
    assert_eq!(found.largest.iter().map(|u| u.name.as_str()).collect::<Vec<_>>(), names[..6]);
    assert_eq!(found.unread_processes, 2);
}

#[cfg(target_os = "macos")]
#[test]
fn macos_gives_the_path_of_a_running_program() {
    let program = SystemProcesses.program(std::process::id() as i32).unwrap();
    assert_eq!(program.canonicalize().unwrap(), std::env::current_exe().unwrap().canonicalize().unwrap());
}

#[cfg(target_os = "macos")]
#[test]
fn macos_lists_the_processes_of_other_users_too() {
    // launchd, which runs as root.
    assert!(SystemProcesses.list().iter().any(|p| p.id == 1 && p.name == "launchd"));
}
