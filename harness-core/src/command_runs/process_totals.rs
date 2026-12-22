//! Adds up what a command's processes used from the looks taken while it ran.

use super::*;

/// What a finished command used in all. `written_bytes` is a minimum: what a process wrote after the last look at it is
/// missing, and a process that lives between two looks is missed. A cargo build that left 519 MB counted 271 MB.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CommandUsage {
    pub processor_seconds: f64,
    pub peak_memory_bytes: u64,
    pub written_bytes: u64,
}

#[derive(Default)]
pub(super) struct ProcessTotals {
    processor_seconds: f64,
    peak_memory_bytes: u64,
    /// The bytes each process had written when last seen: a process that ends takes its count with it.
    written_bytes: HashMap<i32, u64>,
}

impl ProcessTotals {
    /// Adds one look at the command's running processes.
    pub(super) fn add(&mut self, look: &[(i32, ProcessUsage)]) {
        // An ended child's time moves to its parent, so the sum only drops while a child waits to be collected.
        let processor_seconds = look.iter().map(|(_, u)| u.processor_seconds).sum();
        self.processor_seconds = self.processor_seconds.max(processor_seconds);
        self.peak_memory_bytes = self
            .peak_memory_bytes
            .max(look.iter().map(|(_, u)| u.memory_bytes).sum());
        self.written_bytes
            .extend(look.iter().map(|(id, u)| (*id, u.written_bytes)));
    }

    pub(super) fn usage(&self) -> CommandUsage {
        CommandUsage {
            processor_seconds: self.processor_seconds,
            peak_memory_bytes: self.peak_memory_bytes,
            written_bytes: self.written_bytes.values().sum(),
        }
    }
}
