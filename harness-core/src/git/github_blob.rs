//! A file's page on GitHub, for the file viewer's GitHub button.

use super::*;

/// `(owner, repo)` of a GitHub remote URL: `git@github.com:OWNER/REPO`, `ssh://git@github.com/OWNER/REPO` or
/// `https://github.com/OWNER/REPO`, with or without `.git`. Any other host, or a path that is not two segments, gives None.
pub fn github_remote(url: &str) -> Option<(&str, &str)> {
    let url = url.trim().trim_end_matches('/');
    let path = [
        "git@github.com:",
        "ssh://git@github.com/",
        "https://github.com/",
    ]
    .iter()
    .find_map(|p| url.strip_prefix(p))?;
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, repo) = path.split_once('/')?;
    (name_part(owner) && name_part(repo)).then_some((owner, repo))
}

/// The GitHub page of `file`: `https://github.com/OWNER/REPO/blob/REF/PATH` for the repository holding it, whose `origin`
/// remote is on GitHub. REF is the checked-out branch when its upstream is on `origin`, else the branch `origin/HEAD`
/// points at. None when the file does not exist or is in no repository, `origin` is not GitHub, or neither branch is known.
pub fn github_blob_url(file: &Path) -> Option<String> {
    let file = file.canonicalize().ok()?;
    let dir = file.parent()?;
    let root = real(Path::new(
        run("git", dir, &["rev-parse", "--show-toplevel"])
            .ok()?
            .trim(),
    ));
    let relative = file.strip_prefix(&root).ok()?.to_str()?;
    let remote = run("git", dir, &["remote", "get-url", "origin"]).ok()?;
    let (owner, repo) = github_remote(&remote)?;
    let reference = pushed_branch(dir).or_else(|| default_branch(dir))?;
    Some(format!(
        "https://github.com/{owner}/{repo}/blob/{}/{}",
        url_path(&reference),
        url_path(relative)
    ))
}

/// The checked-out branch at `dir`, if its upstream is a branch of `origin`; the upstream's name, which is the one GitHub knows.
fn pushed_branch(dir: &Path) -> Option<String> {
    let upstream = run(
        "git",
        dir,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    )
    .ok()?;
    upstream
        .trim()
        .strip_prefix("origin/")
        .filter(|b| !b.is_empty())
        .map(String::from)
}
