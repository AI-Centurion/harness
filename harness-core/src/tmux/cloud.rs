//! Cloud sessions: starting one, and reading its id and repository.

use super::*;

/// The `session_…` ID if `text` is `session_<letters and digits>` or `https://claude.ai/code/` and that,
/// optionally followed by `/`, `?` or `#` and anything after; None for anything else.
pub fn cloud_session_id(text: &str) -> Option<&str> {
    let id = match text.strip_prefix("https://claude.ai/code/") {
        Some(rest) => &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())],
        None => text,
    };
    let chars = id.strip_prefix("session_")?;
    (!chars.is_empty() && chars.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(id)
}

/// The `owner/name` and the line, if the tmux session `name`'s pane shows the line `claude --teleport`
/// prints when run outside a checkout of the session's repository:
/// `Run claude --teleport <id> from a checkout of <owner>/<name>.` An error when the session is gone.
pub fn teleport_repo(name: &str) -> Result<Option<(String, String)>, String> {
    // -J joins lines the pane's width wrapped, so the line is whole however narrow the pane.
    let out = tmux(&["capture-pane", "-p", "-J", "-t", &format!("={name}:")])?;
    if !out.status.success() {
        return Err("The session has ended.".into());
    }
    // While Claude runs (`claude*`, as the user's tmux config matches it) the line may be conversation text; the CLI exits after printing it.
    let cmd = tmux(&["display-message", "-p", "-t", &format!("={name}:"), "#{pane_current_command}"])?;
    if String::from_utf8_lossy(&cmd.stdout).trim().starts_with("claude") {
        return Ok(None);
    }
    Ok(String::from_utf8_lossy(&out.stdout).lines().find_map(|l| {
        let l = l.trim();
        let repo = l.strip_prefix("Run claude --teleport ")?.split_once(" from a checkout of ")?.1.strip_suffix('.')?;
        // Goes to `gh repo clone` as an argument, so only owner/name of the characters GitHub allows.
        crate::git::repo_name(repo).ok()?;
        Some((repo.to_string(), l.to_string()))
    }))
}

/// Creates a detached tmux session in `folder`, named `harness-cloud-<folder name>` with a number added if that name
/// is taken, signed in with `login`, and returns its name. It runs `claude --teleport <session ID>` when `text` is an existing
/// cloud session's ID or claude.ai/code link (see `cloud_session_id`), else `claude --cloud <text>`, which starts a
/// new cloud session on that task.
pub fn start_cloud(folder: &str, text: &str, login: &Login) -> Result<String, String> {
    let command = build_cloud_command(text)?;
    let path = Path::new(folder);
    if !path.is_dir() {
        return Err("This folder no longer exists.".into());
    }
    let base = name_cloud_session(path);
    for i in 1..100 {
        let name = if i == 1 { base.clone() } else { format!("{base}-{i}") };
        // new-session refuses a taken name, so an existing session is never touched.
        let out = tmux(&["new-session", "-d", "-s", &name, "-c", folder])?;
        if out.status.success() {
            return run_in_cloud_session(&name, login, &command).map(|_| name);
        }
        let err = String::from_utf8_lossy(&out.stderr);
        if !err.contains("duplicate session") {
            return Err(err.lines().next().unwrap_or("tmux could not start a session.").trim().to_string());
        }
    }
    Err(format!("tmux sessions {base} to {base}-99 all exist already."))
}

/// A `start_cloud` task that keeps something running in the cloud session: write `value` to the file `name` in the
/// session's `~/.harness-build`, readable only by its user, then run `command` in the repository's folder in the
/// background with its output in `~/.harness-build/log`, and keep the session open while it runs. `value` is in the
/// task because nothing else reaches the session; the task tells Claude never to print it.
pub fn keep_running_task(goal: &str, (name, value): (&str, &str), command: &str) -> String {
    let put = crate::codespace::put_file_command(name);
    format!(
        "{goal} In the repository's folder, run `printf %s {} | ({put})`, then run `{command}` in the background with \
         its output going to ~/.harness-build/log, and keep this session open while it runs. It takes several \
         minutes; when ~/.harness-build/log ends with an error, say what it was. Never print what you wrote to \
         ~/.harness-build/{name}.",
        shell_quote(value)
    )
}

/// The `claude` command `start_cloud` runs for `text`: `--teleport` for a cloud session's ID or link, else `--cloud`
/// with `text` as the task. An error for empty text or text starting with `-`.
pub(super) fn build_cloud_command(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Paste a cloud session's address, or type a task to start a new one.".into());
    }
    // `--cloud` takes an optional value, so text starting with `-` would be read as an option.
    if text.starts_with('-') {
        return Err("The text cannot start with \"-\".".into());
    }
    Ok(match cloud_session_id(text) {
        // `claude --cloud <id>` needs an account switch to attach; teleport resumes it here instead.
        Some(id) => format!("claude --teleport {}", shell_quote(id)),
        None => format!("claude --cloud {}", shell_quote(text)),
    })
}

/// `harness-cloud-<folder name>`, with every character but letters, digits, `-` and `_` turned into `-`.
pub(super) fn name_cloud_session(folder: &Path) -> String {
    // tmux reads `.` and `:` in a target as window and pane separators.
    format!("{PREFIX}cloud-{}", folder.file_name().unwrap_or_default().to_string_lossy())
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect()
}

/// Gives the new tmux session `name` the account, then runs `command` in its pane, leaving a shell after it; ends the
/// session if either fails.
pub(super) fn run_in_cloud_session(name: &str, login: &Login, command: &str) -> Result<(), String> {
    // The pane's shell started before the environment was set, so it is started again, running the command.
    let target = format!("={name}:");
    let respawn = [vec!["respawn-pane".into(), "-k".into(), "-t".into(), target], pane_command(&default_shell(), command)].concat();
    set_account(name, login)
        .and_then(|_| tmux_ok(&respawn.iter().map(String::as_str).collect::<Vec<_>>()))
        .inspect_err(|_| kill(name))
}
