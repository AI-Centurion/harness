//! The account's fork of HARNESS_REPO: made or reused, then its main brought to upstream main's commit. The sync
//! works through the REST API rather than `gh repo sync`, which fails on a fork with no main branch or one whose
//! main shares no history with upstream main (an old fork from before HARNESS_REPO's history was moved).

use super::*;

/// Forks HARNESS_REPO on `gh`'s signed-in account, or reuses its fork. Gives back the account's
/// login and the fork, as owner/name.
pub(super) fn fork_harness() -> Result<(String, String), String> {
    let login = login()?;
    run(&["repo", "fork", HARNESS_REPO, "--clone=false"])?;
    let fork = fork_of(&login)?;
    Ok((login, fork))
}

/// `login`'s fork of HARNESS_REPO, as owner/name. Asked of GitHub, not built from HARNESS_REPO's name: a fork made
/// before the repository was renamed, or renamed by its owner, keeps its own name.
fn fork_of(login: &str) -> Result<String, String> {
    let jq = format!(".[] | select(.owner.login == \"{login}\") | .full_name");
    let forks = run(&[
        "api",
        "--paginate",
        &format!("repos/{HARNESS_REPO}/forks"),
        "--jq",
        &jq,
    ])?;
    let fork = forks
        .lines()
        .next()
        .map(str::to_string)
        .ok_or_else(|| format!("GitHub lists no fork of {HARNESS_REPO} owned by {login}."))?;
    let parents = run(&[
        "api",
        &format!("repos/{fork}"),
        "--jq",
        ".parent.full_name, .source.full_name",
    ])?;
    if !forked_from_harness(&parents) {
        return Err(format!(
            "{fork} is not a fork of {HARNESS_REPO} (GitHub gives its parent as {}).",
            parents.lines().next().unwrap_or("none")
        ));
    }
    Ok(fork)
}

/// Whether the `.parent.full_name, .source.full_name` lines GitHub gives for a repository name HARNESS_REPO.
fn forked_from_harness(parents: &str) -> bool {
    parents
        .lines()
        .any(|name| name.trim().eq_ignore_ascii_case(HARNESS_REPO))
}

/// Brings `fork`'s main to HARNESS_REPO's main: makes it when the fork has none, else merges or moves it.
pub(super) fn sync_main(login: &str, fork: &str) -> Result<(), String> {
    let sha = main_sha(HARNESS_REPO)?.ok_or(format!("{HARNESS_REPO} has no main branch."))?;
    let written = match main_sha(fork)? {
        Some(current) if current == sha => return Ok(()),
        None => run(&[
            "api",
            "-X",
            "POST",
            &format!("repos/{fork}/git/refs"),
            "-f",
            "ref=refs/heads/main",
            "-f",
            &format!("sha={sha}"),
        ]),
        Some(_) => merge_or_move_main(fork, &sha),
    };
    written.map(drop).map_err(|e| sync_error(login, fork, e))
}

/// Merges upstream main into `fork`'s main, or, when GitHub cannot (no shared history), moves it to `sha`.
fn merge_or_move_main(fork: &str, sha: &str) -> Result<String, String> {
    run(&[
        "api",
        "-X",
        "POST",
        &format!("repos/{fork}/merge-upstream"),
        "-f",
        "branch=main",
    ])
    .or_else(|_| {
        run(&[
            "api",
            "-X",
            "PATCH",
            &format!("repos/{fork}/git/refs/heads/main"),
            "-f",
            &format!("sha={sha}"),
            "-F",
            "force=true",
        ])
    })
}

/// The commit `repo`'s main is on, or none when it has no main.
fn main_sha(repo: &str) -> Result<Option<String>, String> {
    match run(&[
        "api",
        &format!("repos/{repo}/git/ref/heads/main"),
        "--jq",
        ".object.sha",
    ]) {
        Ok(sha) => Ok(Some(sha.trim().to_string())),
        Err(e) if not_found(&e) => Ok(None),
        Err(e) => Err(format!("Could not read {repo}'s main: {e}")),
    }
}

/// Why writing `fork`'s main failed: GitHub answers 404 when the account may read but not write it.
fn sync_error(login: &str, fork: &str, error: String) -> String {
    let push =
        run(&["api", &format!("repos/{fork}"), "--jq", ".permissions.push"]).unwrap_or_default();
    if not_found(&error) && push.trim() != "true" {
        return format!("{login} cannot write to {fork}: `gh`'s sign-in lacks push access to it (`gh auth refresh -s repo` adds it).");
    }
    format!("Could not bring {fork}'s main up to {HARNESS_REPO}'s main: {error}")
}

/// The GitHub login `gh` is signed in as.
fn login() -> Result<String, String> {
    Ok(run(&["api", "user", "--jq", ".login"])?.trim().to_string())
}

/// Runs `gh` with `args` from the home folder, as its signed-in account.
fn run(args: &[&str]) -> Result<String, String> {
    gh(
        &std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir),
        args,
    )
}

/// Whether a `gh api` error is GitHub's 404.
fn not_found(error: &str) -> bool {
    error.contains("HTTP 404")
}

#[cfg(test)]
mod tests;
