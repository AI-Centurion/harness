//! The changes on a branch against its base.

use super::*;

/// The branch a branch's changes are compared with: `name`, as the page shows it, and `rev`, the commit git compares at.
pub struct Base {
    pub(super) name: String,
    rev: String,
}

/// The base branch of `branch`'s latest pull request, open or closed, if GitHub has one; None without a remote, without
/// `gh`, or while GitHub's hourly limit lasts. Kept 5 minutes, so opening a branch's files one after another asks once.
pub(super) fn pull_request_base(cwd: &Path, branch: &str) -> Option<String> {
    let base = cached(
        cwd,
        &format!("base {branch}"),
        Duration::from_secs(300),
        || {
            let out = run(
                "gh",
                cwd,
                &[
                    "pr",
                    "list",
                    "--head",
                    branch,
                    "--state",
                    "all",
                    "--limit",
                    "1",
                    "--json",
                    "baseRefName",
                    "--jq",
                    r#".[0].baseRefName // """#,
                ],
            )?;
            Ok(out.trim().into())
        },
    );
    base.ok()
        .and_then(|v| v.as_str().map(String::from))
        .filter(|b| !b.is_empty())
}

/// `pr_base`, else the default branch (`main`, then `master`, when `origin/HEAD` is not set): the first of them that
/// is here. Each is read from `origin/<name>` before the local branch, which may be behind it.
pub fn choose_base(cwd: &Path, pr_base: Option<String>) -> Result<Base, String> {
    let defaults = default_branch(cwd).map_or_else(
        || vec!["main".to_string(), "master".to_string()],
        |d| vec![d],
    );
    pr_base
        .into_iter()
        .chain(defaults)
        .find_map(|name| {
            let rev = commit_of(cwd, &format!("refs/remotes/origin/{name}"))
                .or_else(|| commit_of(cwd, &format!("refs/heads/{name}")))?;
            Some(Base { name, rev })
        })
        .ok_or_else(|| "This repository has no base branch to compare with.".into())
}

/// The commit `reference` points at, or None if it names none.
pub(super) fn commit_of(cwd: &Path, reference: &str) -> Option<String> {
    run(
        "git",
        cwd,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{reference}^{{commit}}"),
        ],
    )
    .ok()
    .map(|s| s.trim().to_string())
}

/// What `branch`'s changes are read against: its `base` (`choose_base`), the commit at its `tip`, and git's `base...tip`
/// `range`, the changes on the branch since it left the base, leaving out what the base gained since.
pub(super) struct BranchRange {
    base: Base,
    tip: String,
    range: String,
}

pub(super) fn branch_range(cwd: &Path, branch: &str) -> Result<BranchRange, String> {
    let tip = commit_of(cwd, &format!("refs/heads/{branch}"))
        .ok_or_else(|| format!("There is no branch {branch} here."))?;
    let base = choose_base(cwd, pull_request_base(cwd, branch))?;
    let range = format!("{}...{tip}", base.rev);
    Ok(BranchRange { base, tip, range })
}

/// A file a branch changed: `status` is "", added, deleted or renamed, as `DiffFile` has it; `from` is its old path.
#[derive(Serialize, Debug, PartialEq)]
pub struct ChangedFile {
    path: String,
    from: String,
    status: &'static str,
}

/// The files of `git diff --name-status -z` output: a status, then one path, or two for a rename or copy.
pub fn name_status(out: &str) -> Vec<ChangedFile> {
    let mut parts = out.split('\0');
    let mut files = Vec::new();
    while let (Some(code), Some(first)) = (parts.next(), parts.next()) {
        let two = code.starts_with('R') || code.starts_with('C');
        let path = if two {
            parts.next().unwrap_or(first)
        } else {
            first
        };
        let status = match code.chars().next() {
            Some('A') => "added",
            Some('D') => "deleted",
            Some('R') => "renamed",
            _ => "",
        };
        files.push(ChangedFile {
            path: path.into(),
            from: first.into(),
            status,
        });
    }
    files
}

/// `{base, files}`: the name of the branch `branch` is compared with (`choose_base`) and the files it changed since it
/// left that branch, as `name_status` lists them.
pub fn branch_changes(cwd: &Path, branch: &str) -> Result<Value, String> {
    let BranchRange { base, range, .. } = branch_range(cwd, branch)?;
    let out = run(
        "git",
        cwd,
        &["diff", "--no-ext-diff", "--name-status", "-z", "-M", &range],
    )?;
    Ok(serde_json::json!({ "base": base.name, "files": name_status(&out) }))
}

/// `{base, baseCommit, head, file}`: the name of the branch `branch` is compared with, the commit where the branch left
/// it, the commit at its tip, and the diff of the file at `path` (renamed from `from`) since the branch left its base, as
/// `parse_diff` gives it; null if it is unchanged.
pub fn branch_file_diff(
    cwd: &Path,
    branch: &str,
    path: &str,
    from: Option<&str>,
) -> Result<Value, String> {
    if !repo_path_ok(path) || from.is_some_and(|f| !repo_path_ok(f)) {
        return Err("Not a file in this repository.".into());
    }
    let BranchRange { base, tip, range } = branch_range(cwd, branch)?;
    let file = range_file_diff(cwd, &range, path, from, CAPPED)?;
    let left = run("git", cwd, &["merge-base", &base.rev, &tip])?
        .trim()
        .to_string();
    Ok(serde_json::json!({ "base": base.name, "baseCommit": left, "head": tip, "file": file }))
}

/// The diff over git's `range` in the repository at `cwd` of the file at `path` (renamed from `from`), drawn within
/// `caps`; None if the range does not change it.
pub(super) fn range_file_diff(
    cwd: &Path,
    range: &str,
    path: &str,
    from: Option<&str>,
    caps: Caps,
) -> Result<Option<DiffFile>, String> {
    // Paths from the repository's top, taken as written, not as patterns.
    let specs: Vec<String> = [Some(path), from]
        .into_iter()
        .flatten()
        .map(|p| format!(":(top,literal){p}"))
        .collect();
    let mut args = vec!["diff", "--no-ext-diff", "--no-color", "-M", range, "--"];
    args.extend(specs.iter().map(String::as_str));
    let out = run("git", cwd, &args)?;
    Ok(parse_diff_within(&out, caps)
        .into_iter()
        .find(|f| f.path == path))
}
