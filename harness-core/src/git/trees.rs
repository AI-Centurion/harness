//! The state of a working tree and the slot it sits in.

use super::*;

/// Whether a `git status --porcelain` entry is an untracked `.DS_Store` file, which Finder writes into any folder it shows.
pub(super) fn is_ds_store(entry: &str) -> bool {
    entry.strip_prefix("?? ").is_some_and(|f| Path::new(f).ends_with(".DS_Store"))
}

/// Whether the working tree at `path` has uncommitted changes or untracked files other than `.DS_Store`; true if git
/// cannot tell.
pub fn dirty(path: &Path) -> bool {
    run("git", path, &["status", "--porcelain", "-z", "--untracked-files=all"]).map_or(true, |s| s.split('\0').any(|e| !e.is_empty() && !is_ds_store(e)))
}

/// Whether the working tree `path` exists, has `branch` checked out and nothing uncommitted.
pub fn on_branch(path: &Path, branch: &str) -> bool {
    path.is_dir() && run("git", path, &["branch", "--show-current"]).is_ok_and(|b| b.trim() == branch) && !dirty(path)
}

/// The main checkout of the repository that holds `path`, also when `path` is a linked working tree.
pub fn main_checkout(path: &Path) -> Option<String> {
    let common = run("git", path, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).ok()?;
    Some(Path::new(common.trim()).parent()?.to_string_lossy().into_owned())
}

/// Whether `path` is a slot of a pool (`take_slot`): its folder is named `wt-<n>`, followed by `-<agent name>`
/// (`slot_name`), or as in an old pool: `wtc-<n>` in the conversations' (`old_conversation_pool`), or `agent-<n>` in
/// those of one repository each (`sweep_pools`).
pub fn is_slot(path: &Path) -> bool {
    slot_number(path).is_some()
}

/// The `<n>` of a slot's name (`is_slot`).
pub(super) fn slot_number(path: &Path) -> Option<usize> {
    slot_parts(path).map(|(_, n)| n)
}

/// The kind and the `<n>` of a slot's name (`is_slot`): `("wt", 2)` for `wt-2-odd-yak`, `("wtc", 1)` for `wtc-1`.
pub(super) fn slot_parts(path: &Path) -> Option<(&'static str, usize)> {
    let name = path.file_name()?.to_str()?;
    ["wt", "wtc", "agent"].into_iter().find_map(|kind| {
        let rest = name.strip_prefix(kind)?.strip_prefix('-')?;
        let (n, agent) = rest.split_once('-').map_or((rest, None), |(n, a)| (n, Some(a)));
        let numbered = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
        (numbered && agent != Some("")).then(|| Some((kind, n.parse().ok()?))).flatten()
    })
}

/// Whether `a` and `b` are the same slot: the same pool folder and number, and the same agent's name or no agent's name
/// on one of them, as when a holder's record has the slot's name from before slots were named for agents. Under two
/// agents' names it changed hands in between (`rename_slot`), so the older name's record is stale.
pub fn same_slot(a: &Path, b: &Path) -> bool {
    let number = slot_number(a);
    let agents = [a, b].map(slot_agent);
    let agent_fits = agents[0].is_none() || agents[1].is_none() || agents[0] == agents[1];
    number.is_some() && number == slot_number(b) && agent_fits && a.parent().map(real) == b.parent().map(real)
}

/// The agent's name in a slot's name (`slot_name`), as `odd-yak` in `wt-2-odd-yak`; None for none.
pub(super) fn slot_agent(path: &Path) -> Option<&str> {
    path.file_name()?.to_str()?.splitn(3, '-').nth(2)
}

/// Free disk space below which Settings warn (macOS has quit the VPN app the phone connects through to free space at a
/// few GB free), conversations wait for a working tree and a pool grows no further.
pub const LOW_DISK: u64 = 10_000_000_000;

/// Free disk space below which Harness removes the ignored files and build caches of free working trees, so that the
/// disk seldom gets down to `LOW_DISK`.
pub const CLEAN_BELOW: u64 = 25_000_000_000;

/// Bytes free to an ordinary user on the disk holding `path`.
// macOS counts the free blocks in 32 bits, Linux in 64, where the conversion does nothing.
#[cfg_attr(target_os = "linux", allow(clippy::useless_conversion))]
pub fn free_space(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: a NUL-terminated path, and a zeroed struct that statvfs fills.
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(path.as_ptr(), &mut s) } == 0).then(|| u64::from(s.f_bavail) * s.f_frsize)
}
