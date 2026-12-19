//! The copy of a repository the triager reads.

use super::*;

/// Where triagers read repository `main`: a detached working tree of it under `home`, named for its path.
pub fn triage_copy(home: &Path, main: &Path) -> PathBuf {
    home.join("harness-harness/triage").join(folder_key(main))
}

/// A folder name for the repository whose main checkout is `main`: its path with `/` as `-`, as
/// `Users-will-workspace-harness` for `/Users/will/workspace/harness`.
pub(super) fn folder_key(main: &Path) -> String {
    main.to_string_lossy()
        .trim_start_matches('/')
        .replace('/', "-")
}

/// Puts the triage copy of repository `main` (`triage_copy`) at GitHub's default branch, making it first. Locked, so
/// `sweep_repo` never removes it. Nothing when `main` is no git repository with an `origin`.
pub fn update_triage_copy(home: &Path, main: &Path) -> Result<(), String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let Some(default) = default_branch(main) else {
        return Ok(());
    };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let copy = triage_copy(home, main);
    let target = format!("origin/{default}");
    run("git", main, &["fetch", "--quiet", "origin", &default])?;
    if copy.join(".git").exists() {
        run(
            "git",
            &copy,
            &["checkout", "--quiet", "--force", "--detach", &target],
        )
        .map(drop)
    } else {
        // A folder left from a removed working tree would make `worktree add` fail.
        let _ = run("git", main, &["worktree", "prune"]);
        run(
            "git",
            main,
            &[
                "worktree",
                "add",
                "--quiet",
                "--lock",
                "--detach",
                &copy.to_string_lossy(),
                &target,
            ],
        )
        .map(drop)
    }
}
