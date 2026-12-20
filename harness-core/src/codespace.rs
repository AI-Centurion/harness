//! GitHub Codespaces through `gh codespace`: making one on a repository, putting a secret file in it, running a
//! command in it, and deleting it. Each call can run as another GitHub account than the one `gh` is signed in as: its
//! token is read from a file only this user can read and handed to `gh` as `GH_TOKEN`, never as an argument, so it is
//! in no process list and no log.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::tmux::shell_quote;

/// The folder of the codespace's home that holds the files the build reads (`put_file`).
pub const BUILD_DIR: &str = ".harness-build";
/// Stopped after this long without a terminal or SSH connection: the longest GitHub allows, as the development copy
/// is used through the relay, which does not count as activity.
const IDLE_TIMEOUT: &str = "240m";
/// Deleted this long after it stops, if no one deletes it first.
const RETENTION: &str = "24h";

/// `gh` with the token in the file `token`, when given, as `GH_TOKEN`; never waiting for input.
pub fn gh(token: Option<&Path>) -> Result<Command, String> {
    let mut command = Command::new("gh");
    command.env("GH_PROMPT_DISABLED", "1").env("GIT_TERMINAL_PROMPT", "0");
    if let Some(file) = token {
        let value = std::fs::read_to_string(file).map_err(|e| format!("Could not read the saved GitHub token: {}", e.kind()))?;
        command.env("GH_TOKEN", value.trim());
    }
    Ok(command)
}

/// Runs `command` with `input` on stdin, and gives back its output, or its last line of errors.
pub fn output(mut command: Command, input: &str) -> Result<String, String> {
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "`gh` is not installed or not on the app's PATH.".to_string(),
        _ => e.to_string(),
    })?;
    // Dropped after writing, so the command sees the end of its input.
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("gh failed.").trim().to_string())
}

/// The arguments that make a codespace named `display` on `repo`'s main.
pub fn create_args(repo: &str, display: &str) -> Vec<String> {
    let args = ["codespace", "create", "--repo", repo, "--branch", "main", "--display-name", display];
    let limits = ["--idle-timeout", IDLE_TIMEOUT, "--retention-period", RETENTION, "--default-permissions"];
    args.iter().chain(&limits).map(|a| a.to_string()).collect()
}

/// Makes a codespace on `repo`'s main and gives back its name.
pub fn create(token: Option<&Path>, repo: &str, display: &str) -> Result<String, String> {
    let mut command = gh(token)?;
    command.args(create_args(repo, display));
    let out = output(command, "")?;
    out.lines().rev().map(str::trim).find(|l| !l.is_empty()).map(str::to_string).ok_or("gh made no codespace.".into())
}

/// The remote command that writes its input to `~/BUILD_DIR/<name>`, readable only by the codespace's user.
pub fn put_file_command(name: &str) -> String {
    let path = format!("~/{BUILD_DIR}/{name}");
    format!("umask 077 && mkdir -p ~/{BUILD_DIR} && cat > {path}")
}

/// Writes `value` to `~/BUILD_DIR/<name>` in `codespace`, through stdin, so it is in no argument.
pub fn put_file(token: Option<&Path>, codespace: &str, name: &str, value: &str) -> Result<(), String> {
    let mut command = gh(token)?;
    command.args(["codespace", "ssh", "--codespace", codespace, "--", &put_file_command(name)]);
    output(command, value).map(|_| ())
}

/// Runs the shell command `remote` in `codespace` and gives back its output.
pub fn run(token: Option<&Path>, codespace: &str, remote: &str) -> Result<String, String> {
    let mut command = gh(token)?;
    command.args(["codespace", "ssh", "--codespace", codespace, "--", remote]);
    output(command, "")
}

/// The shell command line that runs `remote` in `codespace` and stays connected while it runs, as the token file's
/// account when `token` is given: what a server on this Mac runs.
pub fn ssh_line(token: Option<&Path>, codespace: &str, remote: &str) -> String {
    let token = token.map(|t| format!("GH_TOKEN=\"$(cat {})\" ", shell_quote(&t.to_string_lossy()))).unwrap_or_default();
    format!("{token}gh codespace ssh --codespace {} -- {}", shell_quote(codespace), shell_quote(remote))
}

/// Deletes `codespace`, running or not.
pub fn delete(token: Option<&Path>, codespace: &str) -> Result<(), String> {
    let mut command = gh(token)?;
    command.args(["codespace", "delete", "--codespace", codespace, "--force"]);
    output(command, "").map(|_| ())
}

/// Where a codespace on `repo` (`owner/name`) has its clone.
pub fn workspace(repo: &str) -> String {
    format!("/workspaces/{}", repo.rsplit('/').next().unwrap_or(repo))
}

#[cfg(test)]
mod tests;
