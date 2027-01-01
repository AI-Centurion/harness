//! Starting an agent: its folder, login, first message and `claude -p` process.

use super::*;

/// Starts agent `name` in `folder` signed in with `login`, running
/// `command`: a `claude …` command line (without `exec`), to which the stream-json flags are added. The inbox starts
/// afresh with `initialize`, then `first` as a user message if given; the outbox is appended to, so an offset into it
/// stays good across restarts. Returns the agent's handle.
pub fn start(name: &str, folder: &str, login: &Login, command: &str, first: Option<&str>) -> Result<String, String> {
    let handle = format!("{PREFIX}{name}");
    let dir = dir(&handle)?;
    if alive(&handle) {
        return Err("This agent is running already.".into());
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    write_first_inbox(&dir, first)?;
    forget_remote_run(&dir);
    let script = compose_claude_script(&dir, command)?;
    let mut child = prepare_claude_process(&script, folder, login, &handle).spawn().map_err(|e| format!("Could not start claude: {e}"))?;
    std::fs::write(dir.join("pid"), child.id().to_string()).map_err(|e| e.to_string())?;
    write_login(&dir, login)?;
    // Reaped here, so an ended agent is not left a zombie that `alive` would count.
    std::thread::spawn(move || child.wait());
    Ok(handle)
}

/// Notes in `dir` the account and kind the agent runs on, for `account` and `kind` to read back.
pub(super) fn write_login(dir: &Path, login: &Login) -> Result<(), String> {
    std::fs::write(dir.join("account"), &login.account).map_err(|e| e.to_string())?;
    let kind = serde_json::to_string(&login.kind).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("kind"), kind).map_err(|e| e.to_string())
}

/// Starts the inbox afresh: `initialize`, then `first` as a user message if given.
pub(super) fn write_first_inbox(dir: &Path, first: Option<&str>) -> Result<(), String> {
    let init = ClaudeInput::ControlRequest(ControlRequest { request_id: format!("initialize-{}", uuid::Uuid::new_v4()), request: ControlRequestPayload::Initialize(InitializeRequest { hooks: None }) });
    let mut inbox = line(&init)?;
    if let Some(text) = first {
        inbox += &line(&user_message(text, vec![]))?;
    }
    std::fs::write(dir.join("inbox.jsonl"), inbox).map_err(|e| e.to_string())
}

/// The shell script that feeds the inbox to `command`'s claude and appends its output to the outbox and stderr.log.
pub(super) fn compose_claude_script(dir: &Path, command: &str) -> Result<String, String> {
    let without_exec = command.strip_prefix("exec ").unwrap_or(command);
    let claude_args = without_exec.strip_prefix("claude ").ok_or("The command does not start claude.")?;
    let quoted = |f: &str| crate::tmux::shell_quote(&dir.join(f).to_string_lossy());
    // When claude ends, `tail` would wait for the next line of the inbox: `kill 0` ends the whole group at once.
    Ok(format!("tail -n +1 -f {} | claude {} >> {} 2>> {}; kill -TERM 0", quoted("inbox.jsonl"), args(claude_args), quoted("outbox.jsonl"), quoted("stderr.log")))
}

/// `/bin/sh` running `script` in `folder` as a process group of its own, signed in with `login`.
pub(super) fn prepare_claude_process(script: &str, folder: &str, login: &Login, handle: &str) -> Command {
    let mut process = Command::new("/bin/sh");
    process.args(["-c", script])
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .env("HARNESS_ACCOUNT", &login.account)
        // As tmux.rs `tmux` gives a pane: `harness-command`'s folder first, and ~/.cargo/bin.
        .env("PATH", crate::search_path::for_agents())
        // How `harness queue add` and the other commands find the item they run for (main.rs `caller_pane`).
        .env("HARNESS_PANE", handle)
        .env_remove("TMUX_PANE")
        .envs(crate::tmux::AGENT_ENV)
        // Not for an agent in a terminal (tmux.rs), where the user can answer a prompt.
        .envs(crate::git::NETWORK_LIMITS);
    if let Some(ssh) = crate::git::limited_ssh_command(Path::new(folder)) {
        process.env("GIT_SSH_COMMAND", ssh);
    }
    login.apply(&mut process);
    process
}

/// The arguments `claude` runs with: FLAGS, then the command's own.
/// `-p` starts in `default` mode, which sends every tool call to the card; the terminal's mode with none set is `auto`.
pub(super) fn args(claude: &str) -> String {
    if claude.contains("--permission-mode") { format!("{FLAGS} {claude}") } else { format!("{FLAGS} --permission-mode auto {claude}") }
}
