//! The repository at a folder: its working trees, branches and default branch.

use super::*;

#[derive(Serialize)]
pub struct Worktree {
    pub path: String,
    /// The branch checked out there; None when the working tree is detached.
    pub branch: Option<String>,
}

#[derive(Serialize)]
pub struct Branch {
    name: String,
}

/// The repository's linked working trees (less the main one) and its local branches, less the default branch.
#[derive(Serialize)]
pub struct Repo {
    pub worktrees: Vec<Worktree>,
    branches: Vec<Branch>,
}

/// The default branch is the one `origin/HEAD` points at; without that ref (no remote, or never set),
/// `main` and `master` are both taken as default.
pub fn repo(cwd: &Path) -> Result<Repo, String> {
    // Porcelain output is one blank-line-separated block per working tree.
    let worktrees = run("git", cwd, &["worktree", "list", "--porcelain"])?
        .split("\n\n")
        .filter_map(|b| {
            let path = b.lines().find_map(|l| l.strip_prefix("worktree "))?;
            let branch = b.lines().find_map(|l| l.strip_prefix("branch refs/heads/")).map(String::from);
            Some(Worktree { path: path.into(), branch })
        })
        // The first entry is always the main working tree (or the bare directory); only linked ones are listed.
        .skip(1)
        .collect();
    let default = default_branch(cwd);
    let is_default = |l: &str| match &default {
        Some(d) => l == d,
        None => l == "main" || l == "master",
    };
    let branches = run("git", cwd, &["branch", "--format=%(refname:short)"])?
        .lines()
        // Skips the "(HEAD detached at …)" line git adds when no branch is checked out.
        .filter(|l| !l.is_empty() && !l.starts_with('(') && !is_default(l))
        .map(|l| Branch { name: l.into() })
        .collect();
    Ok(Repo { worktrees, branches })
}

/// The branch `origin/HEAD` points at, if that ref is set.
pub fn default_branch(cwd: &Path) -> Option<String> {
    run("git", cwd, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
        .ok()
        .and_then(|r| r.trim().strip_prefix("origin/").map(String::from))
}
