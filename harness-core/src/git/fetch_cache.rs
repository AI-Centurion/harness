//! The cache of GitHub answers, one slot per repository and kind.

use super::*;

/// The last answer of each polled `gh` read, under `"{kind} {repository}"`. Each entry has its own lock,
/// held while `gh` runs, so callers that arrive during a call wait for its answer instead of calling again.
pub(super) type Slot = Arc<Mutex<Option<(Instant, Result<Value, String>)>>>;
pub(super) static CACHE: LazyLock<Mutex<HashMap<String, Slot>>> = LazyLock::new(Mutex::default);

/// One name for every folder of the same GitHub repository: its remotes' URLs and the remote `gh` was told
/// to use, as git's config lists them (shared by a repository's working trees, equal in two clones of it).
/// A folder without remotes is its own repository.
pub(super) fn repo_key(cwd: &Path) -> String {
    match run(
        "git",
        cwd,
        &["config", "--get-regexp", r"^remote\..*\.(url|gh-resolved)$"],
    ) {
        Ok(out) => {
            let mut lines: Vec<String> = out.lines().map(str::to_lowercase).collect();
            lines.sort();
            lines.join("\n")
        }
        Err(_) => cwd.to_string_lossy().into_owned(),
    }
}

pub(super) fn slot(cwd: &Path, kind: &str) -> Slot {
    let key = format!("{kind} {}", repo_key(cwd));
    CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(key)
        .or_default()
        .clone()
}

/// `fetch`'s answer for the repository at `cwd`, or the last one if it is younger than `max_age`.
/// Errors are kept too (a folder that is not on GitHub stays that way), except GitHub's hourly limit:
/// while it lasts, `limit` answers and nothing is fetched.
pub(super) fn cached(
    cwd: &Path,
    kind: &str,
    max_age: Duration,
    fetch: impl FnOnce() -> Result<Value, String>,
) -> Result<Value, String> {
    limited()?;
    let slot = slot(cwd, kind);
    let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, value)) = slot.as_ref() {
        if at.elapsed() < max_age {
            return value.clone();
        }
    }
    // A caller that waited for the lock while the limit was reached does not try again.
    limited()?;
    let value = limit(cwd, fetch());
    if limited().is_ok() {
        *slot = Some((Instant::now(), value.clone()));
    }
    value
}

/// Drops the repository's cached pull request list, after the user changed a pull request, so the next
/// poll shows the change.
pub(super) fn forget(cwd: &Path) {
    forget_kind(cwd, "prs");
}

/// Drops the repository's cached answer of `kind`, so the next poll asks GitHub again.
pub(super) fn forget_kind(cwd: &Path, kind: &str) {
    let key = format!("{kind} {}", repo_key(cwd));
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).remove(&key);
}

/// Calls `forget` when dropped: at the end of an action that changed a pull request, however it ended.
pub(super) struct Forget<'a>(pub(super) &'a Path);

impl Drop for Forget<'_> {
    fn drop(&mut self) {
        forget(self.0)
    }
}
