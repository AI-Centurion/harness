//! Systems other than macOS, where Harness's tests run but the app does not: no process is found, so nothing is
//! measured.

use super::*;

pub struct SystemProcesses;

impl Processes for SystemProcesses {
    fn list(&self) -> Vec<ProcessEntry> {
        vec![]
    }

    fn program(&self, _id: i32) -> Option<PathBuf> {
        None
    }

    fn arguments(&self, _id: i32) -> Option<String> {
        None
    }

    fn usage(&self, _id: i32) -> Option<ProcessUsage> {
        None
    }

    fn current_folder(&self, _id: i32) -> Option<PathBuf> {
        None
    }
}

pub fn process_entry(_id: i32) -> Option<ProcessEntry> {
    None
}
