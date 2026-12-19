//! Removing working trees whose work has merged.

use super::*;

/// Whether merging `tip` into `base` would change nothing: everything on `tip` is already in `base`.
pub(super) fn adds_nothing(cwd: &Path, base: &str, tip: &str) -> bool {
    let git = |args: &[&str]| run("git", cwd, args);
    let (Ok(merged), Ok(tree)) = (
        git(&["merge-tree", "--write-tree", base, tip]),
        git(&["rev-parse", &format!("{base}^{{tree}}")]),
    ) else {
        return false; // Conflicts exit non-zero.
    };
    merged.lines().next() == Some(tree.trim())
}

/// Removes every linked working tree of the git repositories at `folders` that loses nothing, is merged into the default
/// branch, has not changed for a day, is not in use and has no open pull request; and its local branch. Local only:
/// nothing on GitHub changes. A working tree that is one of `folders` stays. Returns a line for each tree removed and for
/// each merged one kept.
pub fn sweep(folders: &[String]) -> Vec<String> {
    let _one_at_a_time = CLEAN_UP.lock().unwrap_or_else(|e| e.into_inner());
    let keep: Vec<PathBuf> = folders.iter().map(PathBuf::from).collect();
    // One lsof for the whole sweep.
    let cwds = process_folders();
    let in_use = |p: &Path| cwds.as_ref().map(|c| runs_in(c, p)).map_err(Clone::clone);
    let mut repos = Vec::new();
    let mut notes = Vec::new();
    for folder in folders {
        let cwd = Path::new(folder);
        // Each repository once, however many of its folders are listed.
        let Ok(common) = run(
            "git",
            cwd,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        ) else {
            continue;
        };
        if repos.contains(&common) {
            continue;
        }
        repos.push(common);
        let prs = std::cell::OnceCell::new();
        let open_pr = |branch: &str| {
            prs.get_or_init(|| {
                run(
                    "gh",
                    cwd,
                    &[
                        "pr",
                        "list",
                        "--state",
                        "open",
                        "--limit",
                        "1000",
                        "--json",
                        "headRefName",
                        "--jq",
                        ".[].headRefName",
                    ],
                )
            })
            .clone()
            .map(|o| o.lines().any(|l| l == branch))
        };
        notes.extend(sweep_repo(cwd, &keep, SystemTime::now(), &in_use, &open_pr));
    }
    notes
}

/// One repository's part of `sweep`. `keep`: folders never removed. `in_use(path)` and `open_pr(branch)`: an Err keeps the tree.
pub(super) fn sweep_repo(
    cwd: &Path,
    keep: &[PathBuf],
    now: SystemTime,
    in_use: &dyn Fn(&Path) -> Result<bool, String>,
    open_pr: &dyn Fn(&str) -> Result<bool, String>,
) -> Vec<String> {
    let git = |args: &[&str]| run("git", cwd, args);
    let Some(default) = default_branch(cwd) else {
        return Vec::new();
    };
    let _ = git(&["fetch", "--quiet", "origin", &default]);
    let base = format!("origin/{default}");
    let mut notes = Vec::new();
    // The first entry is the main working tree, never removed.
    for entry in git(&["worktree", "list", "--porcelain"])
        .unwrap_or_default()
        .split("\n\n")
        .skip(1)
    {
        let field = |k: &str| entry.lines().find_map(|l| l.strip_prefix(k));
        let (Some(path), Some(sha)) = (field("worktree "), field("HEAD ")) else {
            continue;
        };
        let branch = field("branch refs/heads/");
        let p = Path::new(path);
        // Slots are reused, not swept: see `take_slot` and `release_slot`.
        if !p.is_dir()
            || field("locked").is_some()
            || is_slot(p)
            || keep.iter().any(|k| real(k) == real(p))
        {
            continue;
        }
        // A detached working tree counts by its commit.
        if git(&["merge-base", "--is-ancestor", sha, &base]).is_err()
            && !adds_nothing(cwd, &base, sha)
        {
            continue; // Work not yet merged: no note.
        }
        let name = branch.map_or_else(
            || format!("The working tree at {path}"),
            |b| format!("The working tree at {path} (branch `{b}`)"),
        );
        let kept = if !quiet_for_a_day(p, now) {
            Some("it changed in the last 24 hours".to_string())
        } else if in_use(p) != Ok(false) {
            Some("a program has it open, or Harness could not tell".into())
        } else if branch.is_some_and(|b| open_pr(b) != Ok(false)) {
            Some("its branch has an open pull request, or Harness could not tell".into())
        } else {
            remove_worktree(cwd, path).err()
        };
        match kept {
            Some(why) => notes.push(format!(
                "{name} is merged into `{default}` but was kept: {why}"
            )),
            None => {
                let _ = branch.map(|b| git(&["branch", "-D", b]));
                notes.push(format!(
                    "{name} was removed: it was merged into `{default}` and unused for a day."
                ));
            }
        }
    }
    notes
}

/// Whether the working tree at `path` has not changed for 24 hours before `now`, by its git files: HEAD, index and the
/// log of HEAD. False if that cannot be read.
pub(super) fn quiet_for_a_day(path: &Path, now: SystemTime) -> bool {
    let Ok(dir) = run("git", path, &["rev-parse", "--absolute-git-dir"]) else {
        return false;
    };
    let newest = ["HEAD", "index", "logs/HEAD"]
        .iter()
        .filter_map(|f| {
            std::fs::metadata(Path::new(dir.trim()).join(f))
                .and_then(|m| m.modified())
                .ok()
        })
        .max();
    newest.is_some_and(|t| {
        now.duration_since(t)
            .is_ok_and(|d| d >= Duration::from_secs(24 * 3600))
    })
}
