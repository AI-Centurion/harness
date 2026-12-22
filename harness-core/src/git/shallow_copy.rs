//! A read-only copy of a repository's latest commit, kept up to date.

use super::*;

/// Brings the shallow copy of `url` at `dest` up to date and returns `dest`: the first time a `git clone --depth 1`,
/// then a `git fetch --depth 1` and a hard reset to the remote's default branch. A copy that fails to update stays as
/// it was; a failed first clone leaves nothing at `dest` and gives git's error.
pub fn shallow_copy(url: &str, dest: &Path) -> Result<PathBuf, String> {
    if dest.join(".git").is_dir() {
        update_copy(dest);
    } else {
        clone_copy(url, dest)?;
    }
    Ok(dest.to_path_buf())
}

/// Moves the copy at `dest` to the remote's latest commit, or leaves it as it was when the remote cannot be reached.
fn update_copy(dest: &Path) {
    if run("git", dest, &["fetch", "-q", "--depth", "1", "origin"]).is_ok() {
        let _ = run("git", dest, &["reset", "-q", "--hard", "origin/HEAD"]);
    }
}

/// Clones the latest commit of `url` into `dest`, removing whatever a clone that stopped part way left there first, as
/// git will not clone into it, and after a failure.
fn clone_copy(url: &str, dest: &Path) -> Result<(), String> {
    let parent = dest.parent().ok_or("The copy has no parent folder.")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(dest);
    let cloned = run(
        "git",
        parent,
        &[
            "clone",
            "-q",
            "--depth",
            "1",
            "--",
            url,
            &dest.to_string_lossy(),
        ],
    );
    if cloned.is_err() {
        let _ = std::fs::remove_dir_all(dest);
    }
    cloned.map(|_| ())
}
