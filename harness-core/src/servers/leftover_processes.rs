//! Ending the processes that still run from the folder of a server Harness no longer has a row for. Their folder may be
//! gone: a process keeps the path of the folder it runs in.

use std::path::{Path, PathBuf};

use super::{end_group, is_running};
use crate::command_runs::{ProcessEntry, Processes};

/// The process id of launchd, which becomes the parent of a server's shell once the command that started it ends.
const LAUNCHD: i32 = 1;

/// Ends each server's process group among `processes` that runs from a `<project>/<name>` folder under `root` that
/// `abandoned` accepts.
pub(super) fn end_leftover_processes(processes: &impl Processes, root: &Path, abandoned: impl Fn(&Path) -> bool) {
    for process in processes.list().iter().filter(|p| p.parent == LAUNCHD) {
        let folder = processes.current_folder(process.id).and_then(|f| server_folder(root, &f));
        if folder.is_some_and(|f| abandoned(&f)) {
            server_group(process).into_iter().for_each(end_group);
        }
    }
}

/// The `<project>/<name>` folder under `root` that `path` is or is inside of; None for a path anywhere else.
fn server_folder(root: &Path, path: &Path) -> Option<PathBuf> {
    let mut inner = path.strip_prefix(root).ok()?.components();
    Some(root.join(inner.next()?).join(inner.next()?))
}

/// The process group of `process` when it leads it or the leader has ended, as in a server's group. None when another
/// process leads it: that is a program someone started from the folder, such as an agent's, whose group is not the server's.
fn server_group(process: &ProcessEntry) -> Option<u32> {
    // SAFETY: getpgid only reads process state.
    let group = u32::try_from(unsafe { libc::getpgid(process.id) }).ok()?;
    (i64::from(group) == i64::from(process.id) || !is_running(group)).then_some(group)
}
