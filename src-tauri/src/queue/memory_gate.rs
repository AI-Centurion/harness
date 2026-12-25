//! Holding new workers back while the machine is short of memory.

use super::*;

/// Why an item that would start now waits while the hold is on (`memory_held`); the front end's `MEMORY_SHORT` matches it.
pub(super) const MEMORY_SHORT: &str = "Memory is short";

/// Takes the memory mark off every item once workers are no longer `held` back.
pub(super) fn clear_memory_marks(c: &rusqlite::Connection, held: bool) -> Result<(), String> {
    if held {
        return Ok(());
    }
    let items = db::all_queue_items(c)?;
    items.iter().filter(|i| waits_on_memory(i)).try_for_each(|i| db::pause_waiting(c, i.id))
}

fn waits_on_memory(item: &QueueItem) -> bool {
    item.waiting.as_deref() == Some(MEMORY_SHORT)
}

/// What a start pass does with the items it would start (`starts`) when memory is `short` (`memory_held`) or not.
#[derive(Debug, PartialEq)]
pub(super) struct MemoryGate {
    /// The items to start: all of `starts`, or only those whose worker runs on GitHub while memory is short.
    pub(super) start: Vec<i64>,
    /// The items of `starts` to mark as waiting on memory, while it is short.
    pub(super) mark: Vec<i64>,
    /// The items marked as waiting on memory that no longer do: all of them once memory is back, else those no longer
    /// in `starts`.
    pub(super) clear: Vec<i64>,
}

/// Holds back every start on this Mac, "Start now" ones too, while memory is `short`, marking the items held so their panda says
/// why; running workers, checks and conversations carry on. Once it is not, the items start and the marks go.
pub(super) fn memory_gate(starts: &[i64], items: &[QueueItem], short: bool) -> MemoryGate {
    let on_github = |id: &i64| items.iter().any(|i| i.id == *id && runs_on_github(&i.text));
    let (start, held): (Vec<i64>, Vec<i64>) = starts.iter().partition(|id| !short || on_github(id));
    MemoryGate {
        start,
        mark: held.iter().copied().filter(|id| !items.iter().filter(|i| waits_on_memory(i)).any(|i| i.id == *id)).collect(),
        clear: items.iter().filter(|i| waits_on_memory(i)).map(|i| i.id).filter(|id| !held.contains(id)).collect(),
    }
}
