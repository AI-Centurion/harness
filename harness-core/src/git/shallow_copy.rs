//! A read-only copy of a repository's latest commit, kept up to date.

use super::*;

/// Brings the shallow copy of `url` at `dest` up to date and returns `dest`: the first time a `git clone --depth 1`,
/// then a `git fetch --depth 1` and a hard reset to the remote's default branch. A copy that fails to update stays as
/// it was; a failed first clone leaves nothing at `dest` and gives git's error.
pub fn shallow_copy(url: &str, dest: &Path) -> Result<PathBuf, String> {
    if dest.join(".git").is_dir() {
        if run("git", dest, &["fetch", "-q", "--depth", "1", "origin"]).is_ok() {
            let _ = run("git", dest, &["reset", "-q", "--hard", "origin/HEAD"]);
        }
        return Ok(dest.to_path_buf());
    }
    let parent = dest.parent().ok_or("The copy has no parent folder.")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    // A folder left by a clone that stopped part way is not a copy; git will not clone into it.
    let _ = std::fs::remove_dir_all(dest);
    let target = dest.to_string_lossy();
    run("git", parent, &["clone", "-q", "--depth", "1", "--", url, &target]).map_err(|e| {
        let _ = std::fs::remove_dir_all(dest);
        e
    })?;
    Ok(dest.to_path_buf())
}
