//! Claude Code runs that answer one message with one JSON answer matching a schema: the context mapper, the judge and
//! the triager. Each step is its own function, so the triager can start its run before handing it to a thread.

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};

use serde_json::Value;

use crate::accounts::Login;

/// How a run is launched: its session, model, answer schema, tools, settings, system prompt and Harness's plugin
/// folder; with a folder it may also work in, and the models it falls back to, in order, when its own is busy.
pub struct Launch<'a> {
    pub session: &'a str,
    pub model: &'a str,
    pub schema: &'a str,
    pub tools: &'a str,
    pub settings: &'a str,
    pub system_prompt: &'a str,
    pub plugin_folder: &'a Path,
    pub extra_folder: Option<&'a Path>,
    pub fallback_models: &'a [&'a str],
}

/// `claude`'s arguments for `launch`.
pub fn arguments(launch: &Launch) -> Vec<OsString> {
    let mut args: Vec<OsString> = ["-p", "--session-id", launch.session, "--model", launch.model]
        .into_iter()
        .chain(["--output-format", "json", "--json-schema", launch.schema])
        .chain(["--tools", launch.tools, "--permission-mode", "dontAsk", "--settings", launch.settings])
        .chain(["--strict-mcp-config", "--disable-slash-commands", "--exclude-dynamic-system-prompt-sections"])
        .chain(["--append-system-prompt", launch.system_prompt, "--plugin-dir"])
        .map(OsString::from)
        .collect();
    args.push(launch.plugin_folder.into());
    if let Some(folder) = launch.extra_folder {
        args.extend(["--add-dir".into(), folder.into()]);
    }
    if !launch.fallback_models.is_empty() {
        args.extend(["--fallback-model".into(), launch.fallback_models.join(",").into()]);
    }
    args
}

/// The `claude` command for `launch` in `folder`, signed in with `login`, its input and outputs piped.
pub fn command(folder: &Path, launch: &Launch, login: &Login) -> Command {
    let mut cmd = Command::new("claude");
    cmd.current_dir(folder).args(arguments(launch)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    login.apply(&mut cmd);
    cmd
}

/// Starts `cmd`, or says why Claude Code could not start.
pub fn start(mut cmd: Command) -> Result<Child, String> {
    cmd.spawn().map_err(|e| format!("Could not start Claude Code: {e}"))
}

/// Writes `message` to `child`'s input, when piped, and waits for it to end.
pub fn send_and_wait(mut child: Child, message: &str) -> Result<Output, String> {
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(message.as_bytes());
    }
    child.wait_with_output().map_err(|e| e.to_string())
}

/// The JSON result `claude` printed on `stdout`; when it is not JSON, the last non-empty line of `stderr`, or else
/// `no_answer`.
pub fn read_result(stdout: &[u8], stderr: &[u8], no_answer: &str) -> Result<Value, String> {
    serde_json::from_slice(stdout).map_err(|_| {
        let err = String::from_utf8_lossy(stderr);
        err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(no_answer).to_string()
    })
}

/// The structured answer in `result`; when it failed or has none, its result text, or else `no_structured_answer`.
pub fn structured_answer<'a>(result: &'a Value, no_structured_answer: &str) -> Result<&'a Value, String> {
    let answer = &result["structured_output"];
    if result["is_error"] == true || !answer.is_object() {
        return Err(result["result"].as_str().filter(|r| !r.is_empty()).unwrap_or(no_structured_answer).to_string());
    }
    Ok(answer)
}

/// The structured answer in a finished run's outputs, or why there is none (`read_result`, `structured_answer`).
pub fn read_answer(stdout: &[u8], stderr: &[u8], no_answer: &str, no_structured_answer: &str) -> Result<Value, String> {
    let result = read_result(stdout, stderr, no_answer)?;
    structured_answer(&result, no_structured_answer).cloned()
}

/// Starts `cmd`, gives it `message` and reads its structured answer (`read_answer`).
pub fn ask(cmd: Command, message: &str, no_answer: &str, no_structured_answer: &str) -> Result<Value, String> {
    let out = send_and_wait(start(cmd)?, message)?;
    read_answer(&out.stdout, &out.stderr, no_answer, no_structured_answer)
}

#[cfg(test)]
mod tests;
