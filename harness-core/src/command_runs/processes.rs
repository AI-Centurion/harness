//! What the system says about running processes.

use super::*;

mod memory_use;
pub use memory_use::*;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;
#[cfg(not(target_os = "macos"))]
mod unmeasured;
#[cfg(not(target_os = "macos"))]
pub use unmeasured::*;

/// A running process: its id, its parent's id and its program's name.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessEntry {
    pub id: i32,
    pub parent: i32,
    pub name: String,
}

/// What a running process has used so far. `processor_seconds` includes the children that ended and that it collected.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcessUsage {
    pub processor_seconds: f64,
    pub memory_bytes: u64,
    pub written_bytes: u64,
}

/// Where the processes are read: the system (`SystemProcesses`), or a stand-in in tests.
pub trait Processes {
    fn list(&self) -> Vec<ProcessEntry>;
    /// The full path of the process's program.
    fn program(&self, id: i32) -> Option<PathBuf>;
    /// The process's program and arguments, joined.
    fn arguments(&self, id: i32) -> Option<String>;
    fn usage(&self, id: i32) -> Option<ProcessUsage>;
    fn current_folder(&self, id: i32) -> Option<PathBuf>;
}
