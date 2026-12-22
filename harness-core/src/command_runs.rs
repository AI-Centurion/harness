//! What each command an agent runs costs this Mac: seconds, processor time, peak memory and disk written, so that the
//! costly ones can move to GitHub. Claude Code's hooks (hook.rs) and `harness-command check` (check/step_record.rs)
//! leave a file when a command starts and one when it ends (run_files.rs), as a sandboxed command may not write the
//! app's database. The app looks at the files and the commands' processes up to five times a second (recorder.rs) and
//! saves a row for each finished command (db/command_runs.rs).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

mod hook;
mod process_totals;
mod processes;
mod recorder;
mod run_files;
mod running_processes;
pub use hook::*;
pub use process_totals::*;
pub use processes::*;
pub use recorder::*;
pub use run_files::*;

#[cfg(test)]
mod tests;
