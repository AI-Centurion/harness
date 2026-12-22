//! Harness's one-shot Claude runs on Slack text (the Slack triager, the voice writer): print mode with no tools
//! whatever the persona says, or only the tools that read files when given folders to read, no settings files, no MCP servers, no plugins and no slash commands, in an
//! empty folder named after the persona's role, with an answer that must match a JSON schema. The message, with any
//! images, goes in as one stream-json user message, and the answer comes back as stream-json lines. Each run is
//! recorded in the System project (system_runs.rs), and its transcript kept for the user to read.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::{accounts, personas, with_db, Db};

/// An image the run is shown: its media type and bytes.
pub struct Image {
    pub media_type: &'static str,
    pub bytes: Vec<u8>,
}

/// What a run is given: the message, its images, and the folders it may read.
pub struct Ask<'a> {
    pub message: &'a str,
    pub images: &'a [Image],
    pub folders: &'a [String],
}

/// Runs the persona with `role` on `ask`, able to read its folders and nothing else, recorded in the System project
/// under `title`; its answer in the shape of `schema`.
pub fn run(
    app: &AppHandle,
    role: &str,
    title: &str,
    schema: &Value,
    ask: Ask,
) -> Result<Value, String> {
    crate::system_runs::recorded(app, role, title, |session| {
        run_as(app, role, schema, &ask, session)
    })
}

fn run_as(
    app: &AppHandle,
    role: &str,
    schema: &Value,
    ask: &Ask,
    session: &str,
) -> Result<Value, String> {
    let db = app.state::<Db>();
    let me = with_db(&db, |c| personas::role(c, role))?;
    let login = accounts::login(
        &db,
        &with_db(&db, |c| accounts::pick_claude(c, Some(accounts::AUTO)))?,
    )?;
    let folder = crate::commands::settings::data_dir(app)?.join(role);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let model = if me.model.is_empty() {
        "haiku"
    } else {
        me.model.as_str()
    };
    let mut cmd = Command::new("claude");
    cmd.current_dir(&folder)
        .args(args(
            model,
            &me.body,
            &schema.to_string(),
            ask.folders,
            session,
        ))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    login.apply(&mut cmd);
    answer(
        &output(cmd, &user_message(ask.message, ask.images))?,
        &me.name,
    )
}

/// What `cmd` prints when given `message` on its standard input.
pub(super) fn output(mut cmd: Command, message: &str) -> Result<Vec<u8>, String> {
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not start Claude Code: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(message.as_bytes());
    }
    Ok(child.wait_with_output().map_err(|e| e.to_string())?.stdout)
}

/// The one stream-json line `claude` reads: a user message with the images, then the text.
pub fn user_message(message: &str, images: &[Image]) -> String {
    let image = |i: &Image| json!({ "type": "image", "source": { "type": "base64", "media_type": i.media_type, "data": crate::git::base64(&i.bytes) } });
    let mut content: Vec<Value> = images.iter().map(image).collect();
    content.push(json!({ "type": "text", "text": message }));
    json!({ "type": "user", "message": { "role": "user", "content": content } }).to_string() + "\n"
}

/// The structured answer in the result line of `claude`'s stream-json output, or why there is none.
pub fn answer(stdout: &[u8], persona: &str) -> Result<Value, String> {
    let none = || format!("The {persona} persona gave no answer.");
    let mut lines = stdout
        .rsplit(|b| *b == b'\n')
        .filter_map(|line| serde_json::from_slice::<Value>(line).ok());
    let v = lines.find(|v| v["type"] == "result").ok_or_else(none)?;
    match &v["structured_output"] {
        answer @ Value::Object(_) if v["is_error"] != true => Ok(answer.clone()),
        _ => Err(v["result"]
            .as_str()
            .filter(|r| !r.is_empty())
            .map(String::from)
            .unwrap_or_else(none)),
    }
}

/// The tools a run given folders has: they read files and change nothing.
pub const READ_TOOLS: &str = "Read,Grep,Glob";

/// `claude`'s arguments for a locked-down run. With `folders`, it gets the tools that read files and those folders as
/// working directories; `dontAsk` refuses anything that would need asking, so reads outside them fail. It runs as
/// Claude Code session `session`.
pub fn args(
    model: &str,
    instructions: &str,
    schema: &str,
    folders: &[String],
    session: &str,
) -> Vec<String> {
    let tools = if folders.is_empty() { "" } else { READ_TOOLS };
    let args = [
        "-p",
        "--model",
        model,
        "--tools",
        tools,
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--disable-slash-commands",
    ];
    let args = args
        .into_iter()
        .chain(["--session-id", session, "--permission-mode", "dontAsk"]);
    let args = args.chain([
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
    ]);
    let args = args
        .chain(["--json-schema", schema, "--system-prompt", instructions])
        .map(String::from);
    args.chain(
        folders
            .iter()
            .flat_map(|f| ["--add-dir".to_string(), f.clone()]),
    )
    .collect()
}
