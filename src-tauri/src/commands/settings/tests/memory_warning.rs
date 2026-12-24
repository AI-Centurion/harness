//! The warning that new workers wait because memory is short.

use super::*;
use harness_core::command_runs::{MemoryUse, MemoryUser};

fn brave(unread_processes: usize) -> MemoryUse {
    MemoryUse { largest: vec![MemoryUser { name: "Brave Browser".into(), bytes: 3 << 30 }], unread_processes }
}

#[test]
fn the_warning_lists_the_users_while_workers_are_held_and_goes_with_the_hold() {
    let warning = memory_warning(true, || brave(0)).unwrap();
    assert_eq!(warning.title, "The Mac is short of memory");
    assert!(warning.description.starts_with("New workers on this Mac wait"), "{}", warning.description);
    assert!(!warning.description.contains("did not let"), "{}", warning.description);
    assert_eq!(warning.memory_users, brave(0).largest);
    assert!(memory_warning(false, || panic!("the processes are read only while workers are held")).is_none());
}

#[test]
fn the_warning_says_how_many_processes_could_not_be_read() {
    let description = |unread| memory_warning(true, || brave(unread)).unwrap().description;
    assert!(description(1).ends_with("the memory of 1 process, so it is not counted below."));
    assert!(description(212).ends_with("the memory of 212 processes, so they are not counted below."));
}

#[test]
fn harness_agents_are_told_apart_from_other_tmux_sessions() {
    assert_eq!(agent_group_name("queue-item-12"), Some("Harness workers"));
    assert_eq!(agent_group_name("harness-dev-queue-item-12"), Some("Harness workers"));
    assert_eq!(agent_group_name("queue-talk-12-opus"), Some("Harness conversations"));
    assert_eq!(agent_group_name("harness-assistant"), Some("Harness conversations"));
    assert_eq!(agent_group_name("api-main"), None);
}
