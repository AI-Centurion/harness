//! Deleting a merged branch, here and on GitHub, and freeing its working trees.

use super::*;

/// Fast-forwards the clean local working tree that has `branch` checked out to GitHub's tip of it. None if there is
/// no such tree or it moved; else a note on why it did not (uncommitted changes, or the branch diverged).
pub(super) fn fast_forward_worktree(cwd: &Path, branch: &str) -> Option<String> {
    let list = run("git", cwd, &["worktree", "list", "--porcelain"]).ok()?;
    let target = format!("branch refs/heads/{branch}");
    let entry = list
        .split("\n\n")
        .find(|e| e.lines().any(|l| l == target))?;
    let dir = Path::new(entry.lines().find_map(|l| l.strip_prefix("worktree "))?);
    if !run(
        "git",
        dir,
        &["status", "--porcelain", "--untracked-files=no"],
    )
    .is_ok_and(|s| s.is_empty())
    {
        return Some(format!(
            "The working tree at {} was not updated: it has uncommitted changes.",
            dir.display()
        ));
    }
    fast_forward(dir, branch)
        .err()
        .map(|e| format!("The working tree at {} was not updated: {e}", dir.display()))
}

/// `git fetch origin <branch>`, then `git merge --ff-only origin/<branch>` in `dir`: never a merge commit.
pub(super) fn fast_forward(dir: &Path, branch: &str) -> Result<String, String> {
    run("git", dir, &["fetch", "origin", branch]).and_then(|_| {
        run(
            "git",
            dir,
            &["merge", "--ff-only", &format!("origin/{branch}")],
        )
    })
}

/// After the merge of `branch` at `head` into `into` (the default branch, or another pull request's branch): fast-forwards
/// the local default branch, deletes `branch` on
/// GitHub if its tip there is still `head`, removes a clean working tree that has it checked out (a slot is freed, its files
/// stashed), and deletes the local branch if its
/// tip is `head` or an ancestor of it (no commits of its own). A tip, here or on GitHub, whose merge into `into`
/// would change nothing counts as merged too. A folder on `branch` is switched to the default branch only then. Never forces anything, so uncommitted or unmerged work stays. Returns a note
/// for each step left undone.
pub(super) fn clean_up(
    cwd: &Path,
    branch: &str,
    default: &str,
    into: &str,
    head: &str,
    from_fork: bool,
) -> Vec<String> {
    if branch.is_empty() || default.is_empty() || branch == default {
        return vec![
            "The branch was not cleaned up: its name or the default branch's is unknown.".into(),
        ];
    }
    // None if there is no local branch. Checked before anything else, so a branch with commits made
    // after the merge is never switched away from.
    let tip = run(
        "git",
        cwd,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )
    .ok();
    let tip_merged = tip
        .as_deref()
        .is_some_and(|t| tip_is_merged(cwd, into, head, t.trim()));
    let mut notes = Vec::new();
    notes.extend(update_default_branch(cwd, branch, default, tip_merged));
    if !from_fork {
        notes.extend(delete_merged_branch_on_github(cwd, branch, into, head));
    }
    if tip.is_some() {
        notes.extend(delete_merged_local_branch(cwd, branch, default, tip_merged));
    }
    notes
}

/// Whether commit `sha` is in `cwd`, fetching it from origin by id (so a fork's works too) when it is not.
pub(super) fn has_commit(cwd: &Path, sha: &str) -> bool {
    run(
        "git",
        cwd,
        &["cat-file", "-e", &format!("{sha}^{{commit}}")],
    )
    .is_ok()
        || run("git", cwd, &["fetch", "--quiet", "origin", sha]).is_ok()
}

/// Whether merging commit `sha` into GitHub's `default` would change nothing (such as a merge of the default branch
/// into the pull request's branch, made after the merge).
pub(super) fn adds_nothing_to_default(cwd: &Path, default: &str, sha: &str) -> bool {
    let _ = run("git", cwd, &["fetch", "--quiet", "origin", default]);
    has_commit(cwd, sha) && adds_nothing(cwd, &format!("origin/{default}"), sha)
}

/// Whether the local branch's `tip` is the merged commit `head`, an ancestor of it, or adds nothing to `default`.
/// After "Update and merge" the tip is behind `head`, a commit GitHub made, so `head` is fetched; if that fails, only
/// an equal tip counts.
pub(super) fn tip_is_merged(cwd: &Path, default: &str, head: &str, tip: &str) -> bool {
    !head.is_empty()
        && (tip.eq_ignore_ascii_case(head)
            || has_commit(cwd, head)
                && run("git", cwd, &["merge-base", "--is-ancestor", tip, head]).is_ok()
            || adds_nothing_to_default(cwd, default, tip))
}

/// Step 1 of `clean_up`: fast-forwards the local `default` (never a merge commit), switching to it first from a clean
/// `branch` whose tip is merged. A note if it could not.
pub(super) fn update_default_branch(
    cwd: &Path,
    branch: &str,
    default: &str,
    tip_merged: bool,
) -> Option<String> {
    let git = |args: &[&str]| run("git", cwd, args);
    let current = git(&["branch", "--show-current"])
        .unwrap_or_default()
        .trim()
        .to_string();
    let clean = git(&["status", "--porcelain", "--untracked-files=no"]).is_ok_and(|s| s.is_empty());
    let updated = if current == default {
        fast_forward(cwd, default)
    } else if current == branch && clean && tip_merged {
        git(&["fetch", "origin", default])
            .and_then(|_| git(&["checkout", default]))
            .and_then(|_| git(&["merge", "--ff-only", &format!("origin/{default}")]))
    } else {
        // Refused by git if the default branch is checked out in another working tree or has diverged.
        git(&["fetch", "origin", &format!("{default}:{default}")])
    };
    updated.err().map(|e| format!("The local `{default}` was not updated (it may have diverged from GitHub's or be checked out elsewhere): {e}"))
}

/// Step 2 of `clean_up`: deletes `branch` on GitHub, only if its tip there is the merged commit `head` or adds nothing
/// to `default`, so commits pushed after the merge stay. GitHub may already have deleted it (404). A note if it is kept.
pub(super) fn delete_merged_branch_on_github(
    cwd: &Path,
    branch: &str,
    default: &str,
    head: &str,
) -> Option<String> {
    let encoded = url_path(branch);
    match run(
        "gh",
        cwd,
        &[
            "api",
            &format!("repos/{{owner}}/{{repo}}/git/ref/heads/{encoded}"),
            "--jq",
            ".object.sha",
        ],
    ) {
        Err(e) if e.contains("Not Found") => None,
        Err(e) => Some(format!(
            "The branch `{branch}` was not deleted on GitHub: {e}"
        )),
        Ok(sha)
            if head.is_empty()
                || !sha.trim().eq_ignore_ascii_case(head)
                    && !adds_nothing_to_default(cwd, default, sha.trim()) =>
        {
            Some(format!(
                "The branch `{branch}` was kept on GitHub: it has commits pushed after the merge."
            ))
        }
        Ok(_) => delete_branch_on_github(cwd, branch, &encoded),
    }
}

/// Deletes `branch` (`encoded` for a URL) on GitHub; one already gone counts as deleted. A note if it failed.
pub(super) fn delete_branch_on_github(cwd: &Path, branch: &str, encoded: &str) -> Option<String> {
    let path = format!("repos/{{owner}}/{{repo}}/git/refs/heads/{encoded}");
    let e = run("gh", cwd, &["api", "-X", "DELETE", &path]).err()?;
    (!e.contains("Reference does not exist"))
        .then(|| format!("The branch `{branch}` was not deleted on GitHub: {e}"))
}

/// Steps 3 and 4 of `clean_up`: deletes the local `branch` once its tip is merged and no folder has it checked out,
/// first freeing each linked working tree on it. A note on why it was kept.
pub(super) fn delete_merged_local_branch(
    cwd: &Path,
    branch: &str,
    default: &str,
    tip_merged: bool,
) -> Option<String> {
    let git = |args: &[&str]| run("git", cwd, args);
    if !tip_merged {
        return Some(format!("The local branch `{branch}` was kept: it has commits that are not in the pull request."));
    }
    if git(&["branch", "--show-current"])
        .unwrap_or_default()
        .trim()
        == branch
    {
        return Some(format!(
            "The local branch `{branch}` was kept: it is still checked out in this folder."
        ));
    }
    if let Some(note) = free_worktrees_on(cwd, branch, default) {
        return Some(note);
    }
    let e = git(&["branch", "-D", branch]).err()?;
    // Another git process may have deleted it since the check above; that is not a failure.
    git(&[
        "rev-parse",
        "--verify",
        "--quiet",
        &format!("refs/heads/{branch}"),
    ])
    .is_ok()
    .then(|| format!("The local branch `{branch}` was not deleted: {e}"))
}

/// Frees each linked working tree with `branch` checked out (the first entry, the main working tree, never), stopping
/// at the first that is kept, with a note on why.
pub(super) fn free_worktrees_on(cwd: &Path, branch: &str, default: &str) -> Option<String> {
    let list = run("git", cwd, &["worktree", "list", "--porcelain"]).unwrap_or_default();
    let target = format!("branch refs/heads/{branch}");
    list.split(
        "

",
    )
    .skip(1)
    .filter(|e| e.lines().any(|l| l == target))
    .filter_map(|e| e.lines().find_map(|l| l.strip_prefix("worktree ")))
    .find_map(|path| clear_or_remove_worktree(cwd, path, default).err())
    .map(|note| format!("{note} Its branch `{branch}` was kept."))
}

/// Frees the working tree at `path`: a slot is cleared to `origin/<default>` for the next session, its uncommitted and
/// untracked files stashed under a message naming the slot and the branch, as when Harness hands a slot on (`clear_slot`);
/// any other is removed, and kept if it has uncommitted or untracked files.
pub(super) fn clear_or_remove_worktree(
    cwd: &Path,
    path: &str,
    default: &str,
) -> Result<(), String> {
    let dir = Path::new(path);
    if !is_slot(dir) {
        return remove_worktree(cwd, path);
    }
    clear_slot(dir, &format!("origin/{default}")).map_err(|e| {
        format!(
            "The working tree at {path} was not freed: {}.",
            e.trim().trim_end_matches('.')
        )
    })
}

/// Removes the linked working tree at `path`, never forcing. Untracked `.DS_Store` files (Finder writes them into any
/// folder it shows) are deleted first if they are all that is not committed. Err is a note on why it was kept.
pub(super) fn remove_worktree(cwd: &Path, path: &str) -> Result<(), String> {
    let status = run(
        "git",
        Path::new(path),
        &["status", "--porcelain", "-z", "--untracked-files=all"],
    )
    .unwrap_or_default();
    let entries: Vec<&str> = status.split('\0').filter(|e| !e.is_empty()).collect();
    if !entries.is_empty() && entries.iter().all(|e| is_ds_store(e)) {
        for e in &entries {
            let _ = std::fs::remove_file(Path::new(path).join(&e[3..]));
        }
    }
    let removed = run("git", cwd, &["worktree", "remove", path]);
    if removed.is_ok() || !Path::new(path).exists() {
        return Ok(()); // Gone anyway (another git process removed it first) counts as removed.
    }
    // git checks the tree is clean, deregisters it, then deletes the folder; a file Finder writes meanwhile makes that
    // last step fail. A folder git no longer lists held only committed files, so it goes.
    let listed = run("git", cwd, &["worktree", "list", "--porcelain"]);
    if listed.is_ok_and(|l| {
        !l.lines()
            .filter_map(|l| l.strip_prefix("worktree "))
            .any(|w| real(Path::new(w)) == real(Path::new(path)))
    }) {
        return std::fs::remove_dir_all(path)
            .map_err(|e| format!("The folder {path} was left behind: {e}."));
    }
    Err(format!(
        "The working tree at {path} was not removed: {}.",
        removed
            .err()
            .unwrap_or_default()
            .trim()
            .trim_end_matches('.')
    ))
}
