//! Harness's one-shot Claude runs on Slack text (the Slack triager, the voice writer): print mode with no tools
//! whatever the persona says, or only the tools that read files when given folders to read, no settings files, no MCP servers, no plugins, no slash commands and nothing saved, in an
//! empty folder named after the persona's role, with an answer that must match a JSON schema.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::{accounts, personas, with_db, Db};

/// Runs the persona with `role` on `message`, able to read `folders` and nothing else; its answer in the shape of
/// `schema`.
pub fn run(app: &AppHandle, role: &str, schema: &Value, message: &str, folders: &[String]) -> Result<Value, String> {
    let db = app.state::<Db>();
    let me = with_db(&db, |c| personas::role(c, role))?;
    let login = accounts::login(&db, &with_db(&db, |c| accounts::pick_claude(c, Some(accounts::AUTO)))?)?;
    let folder = crate::commands::settings::data_dir(app)?.join(role);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let model = if me.model.is_empty() { "haiku" } else { me.model.as_str() };
    let mut cmd = Command::new("claude");
    cmd.current_dir(&folder).args(args(model, &me.body, &schema.to_string(), folders)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    login.apply(&mut cmd);
    answer(&output(cmd, message)?, &me.name)
}

/// What `cmd` prints when given `message` on its standard input.
pub fn output(mut cmd: Command, message: &str) -> Result<Vec<u8>, String> {
    let mut child = cmd.spawn().map_err(|e| format!("Could not start Claude Code: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(message.as_bytes());
    }
    Ok(child.wait_with_output().map_err(|e| e.to_string())?.stdout)
}

/// The structured answer in `claude`'s JSON output, or why there is none.
pub fn answer(stdout: &[u8], persona: &str) -> Result<Value, String> {
    let none = || format!("The {persona} persona gave no answer.");
    let v: Value = serde_json::from_slice(stdout).map_err(|_| none())?;
    match &v["structured_output"] {
        answer @ Value::Object(_) if v["is_error"] != true => Ok(answer.clone()),
        _ => Err(v["result"].as_str().filter(|r| !r.is_empty()).map(String::from).unwrap_or_else(none)),
    }
}

/// The tools a run given folders has: they read files and change nothing.
pub const READ_TOOLS: &str = "Read,Grep,Glob";

/// `claude`'s arguments for a locked-down run. With `folders`, it gets the tools that read files and those folders as
/// working directories; `dontAsk` refuses anything that would need asking, so reads outside them fail.
pub fn args(model: &str, instructions: &str, schema: &str, folders: &[String]) -> Vec<String> {
    let tools = if folders.is_empty() { "" } else { READ_TOOLS };
    let args = ["-p", "--model", model, "--tools", tools, "--setting-sources", "", "--strict-mcp-config", "--disable-slash-commands"];
    let args = args.into_iter().chain(["--no-session-persistence", "--permission-mode", "dontAsk", "--output-format", "json"]);
    let args = args.chain(["--json-schema", schema, "--system-prompt", instructions]).map(String::from);
    args.chain(folders.iter().flat_map(|f| ["--add-dir".to_string(), f.clone()])).collect()
}
