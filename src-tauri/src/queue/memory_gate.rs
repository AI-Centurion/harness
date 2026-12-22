//! Holding new workers back while the machine is short of memory.

use super::*;

/// Why an item that would start now waits while macOS memory pressure is high (`memory_short`); the front end's
/// `MEMORY_SHORT` matches it.
pub(super) const MEMORY_SHORT: &str = "Memory is short";

/// macOS's memory pressure level (`sysctl kern.memorystatus_vm_pressure_level`): 1 normal, 2 warning, 4 critical. 1 when
/// it cannot be read, and on any other system.
#[cfg(target_os = "macos")]
pub(super) fn memory_pressure() -> u32 {
    let mut level: u32 = 0;
    let mut size = std::mem::size_of::<u32>();
    let read = unsafe {
        libc::sysctlbyname(
            c"kern.memorystatus_vm_pressure_level".as_ptr(),
            (&mut level as *mut u32).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if read == 0 {
        level
    } else {
        1
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn memory_pressure() -> u32 {
    1
}

/// Whether memory pressure `level` is at warning or critical, when no new worker starts.
pub(super) fn memory_short(level: u32) -> bool {
    level >= 2
}

/// What a start pass does with the items it would start (`starts`) when memory is `short` or not (`memory_gate`).
#[derive(Debug, PartialEq)]
pub(super) struct MemoryGate {
    /// The items to start: all of `starts`, or none while memory is short.
    pub(super) start: Vec<i64>,
    /// The items of `starts` to mark as waiting on memory, while it is short.
    pub(super) mark: Vec<i64>,
    /// The items marked as waiting on memory that no longer do: all of them once memory is back, else those no longer
    /// in `starts`.
    pub(super) clear: Vec<i64>,
}

/// Holds back every start, "Start now" ones too, while memory is `short`, marking the items held so their panda says
/// why; running workers, checks and conversations carry on. Once it is not, the items start and the marks go.
pub(super) fn memory_gate(starts: &[i64], items: &[QueueItem], short: bool) -> MemoryGate {
    let held = if short { starts.to_vec() } else { Vec::new() };
    let marked = |i: &&QueueItem| i.waiting.as_deref() == Some(MEMORY_SHORT);
    MemoryGate {
        start: if short { Vec::new() } else { starts.to_vec() },
        mark: held
            .iter()
            .copied()
            .filter(|id| !items.iter().filter(marked).any(|i| i.id == *id))
            .collect(),
        clear: items
            .iter()
            .filter(marked)
            .map(|i| i.id)
            .filter(|id| !held.contains(id))
            .collect(),
    }
}
