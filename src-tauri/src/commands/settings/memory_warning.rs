//! The warning that new workers wait because memory is short, with what uses it.

use super::*;
use harness_core::command_runs::MemoryUse;

/// The warning while the queue holds new workers back (`held`, `queue::memory_held`); None otherwise, when `read_use`, which
/// asks the system about every process, is not called.
pub(super) fn memory_warning(held: bool, read_use: impl FnOnce() -> MemoryUse) -> Option<Warning> {
    let MemoryUse { largest, unread_processes } = held.then(read_use)?;
    let mut description = "New workers on this Mac wait until more memory is free. Running workers, conversations and workers on GitHub carry on. \
                           To free memory, quit an app you do not need."
        .to_string();
    match unread_processes {
        0 => {}
        1 => description += " macOS did not let Harness read the memory of 1 process, so it is not counted below.",
        n => description += &format!(" macOS did not let Harness read the memory of {n} processes, so they are not counted below."),
    }
    Some(Warning { title: "The Mac is short of memory".into(), description, resets_at: None, memory_users: largest })
}

/// The name each running agent's processes are listed under, by the id of the agent's first process.
pub(super) fn agent_group_names() -> HashMap<i32, &'static str> {
    let agents = harness_core::agent::first_processes().into_iter().chain(tmux::first_processes());
    agents.filter_map(|(name, id)| Some((id, agent_group_name(&name)?))).collect()
}

/// "Harness workers" or "Harness conversations" for the agent or tmux session `name`; None for a session Harness did not start.
pub(super) fn agent_group_name(name: &str) -> Option<&'static str> {
    // A debug build's tmux sessions have its prefix before the name (tmux `start_worker`).
    let name = name.strip_prefix("harness-dev-").unwrap_or(name);
    let starts_with_one_of = |starts: &[&str]| starts.iter().any(|s| name.starts_with(s));
    if starts_with_one_of(&["queue-item-"]) {
        return Some("Harness workers");
    }
    starts_with_one_of(&["queue-talk-", "harness-chat", "harness-assistant"]).then_some("Harness conversations")
}
