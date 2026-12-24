//! Holding new workers back while the machine is short of memory.

use super::*;

/// Why an item that would start now waits while the hold is on (`memory_held`); the front end's `MEMORY_SHORT` matches it.
pub(super) const MEMORY_SHORT: &str = "Memory is short";

/// At macOS's warning level, the hold starts when less than this percent of memory is free.
pub(super) const HOLD_BELOW_PERCENT_FREE: u32 = 15;
/// The hold ends, at the warning level, once this percent of memory is free. It is above the start so that the hold does not go
/// on and off with each reading, and below what a Mac that is always at warning has free, so that such a Mac starts workers.
pub(super) const RELEASE_AT_PERCENT_FREE: u32 = 25;

/// What macOS says about its memory.
#[derive(Debug, Clone, Copy)]
pub(super) struct MemoryReading {
    /// The pressure level (`sysctl kern.memorystatus_vm_pressure_level`): 1 normal, 2 warning, 4 critical.
    pub(super) level: u32,
    /// The percent of memory free (`sysctl kern.memorystatus_level`).
    pub(super) percent_free: u32,
}

impl MemoryReading {
    /// Now's reading. A value that cannot be read, as on any other system, counts as normal: level 1, all of it free.
    fn now() -> MemoryReading {
        let read = |name| read_system_number(name).and_then(|n| u32::try_from(n).ok());
        MemoryReading {
            level: read(c"kern.memorystatus_vm_pressure_level").unwrap_or(1),
            percent_free: read(c"kern.memorystatus_level").unwrap_or(100),
        }
    }
}

#[cfg(target_os = "macos")]
pub(super) fn read_system_number(name: &std::ffi::CStr) -> Option<i32> {
    let mut value: i32 = 0;
    let mut size = std::mem::size_of::<i32>();
    // SAFETY: `name` ends with a zero byte, and `value` holds the `size` bytes given.
    let read = unsafe { libc::sysctlbyname(name.as_ptr(), (&raw mut value).cast(), &mut size, std::ptr::null_mut(), 0) };
    (read == 0).then_some(value)
}

#[cfg(not(target_os = "macos"))]
pub(super) fn read_system_number(_name: &std::ffi::CStr) -> Option<i32> {
    None
}

/// Whether new workers are held back at `reading`, given whether they were `held` before it. Critical always holds and normal
/// never does. A Mac with little memory can sit at warning all day, so warning holds only while little memory is free.
pub(super) fn holds_workers(reading: MemoryReading, held: bool) -> bool {
    match reading.level {
        0 | 1 => false,
        2 | 3 => reading.percent_free < if held { RELEASE_AT_PERCENT_FREE } else { HOLD_BELOW_PERCENT_FREE },
        _ => true,
    }
}

/// Whether new workers on this Mac are held back now because memory is short. Reads the memory at each call and remembers the
/// answer for the next, so the queue and the status warning always agree.
pub fn memory_held() -> bool {
    static HELD: Mutex<bool> = Mutex::new(false);
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    *held = holds_workers(MemoryReading::now(), *held);
    *held
}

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
