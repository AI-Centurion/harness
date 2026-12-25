//! Starting a triager on an item, and retrying the ones that failed.

use super::*;

/// How many times `save_failure` tries, and how long it waits in between.
const SAVE_TRIES: u32 = 10;
const SAVE_AGAIN_AFTER: std::time::Duration = std::time::Duration::from_secs(30);

/// Calls `save`, which records that a triager failed, until it works or `SAVE_TRIES` are used up, calling `pause` between
/// tries: an item whose failure is not saved stays Triaging, where the user cannot start it again. The last error.
pub(super) fn save_failure(save: impl Fn() -> Result<(), String>, pause: impl Fn(std::time::Duration)) -> Result<(), String> {
    for _ in 1..SAVE_TRIES {
        if save().is_ok() {
            return Ok(());
        }
        pause(SAVE_AGAIN_AFTER);
    }
    save()
}

/// Starts a triager for the item, which must already be Triaging under `triager_session_id`, on its own thread, and
/// records the run in the System project.
pub fn start(app: &AppHandle, id: i64, triager_session_id: &str) -> Result<(), String> {
    let db = app.state::<Db>();
    let item = with_db(&db, |c| db::queue_item(c, id))?;
    let project = with_db(&db, |c| db::list_projects(c, true))?
        .into_iter()
        .find(|p| p.id == item.project_id)
        .ok_or("This item's project no longer exists.")?;
    let all = with_db(&db, personas::load)?.personas;
    let personas: Vec<&personas::Persona> = personas::for_work(&all).collect();
    let me = with_db(&db, |c| personas::role(c, personas::TRIAGER))?;
    let home_dir = home(app)?;
    let settings = with_db(&db, |c| crate::plugins::settings_for(c, &home_dir, &me.name))?.to_string();
    let account = with_db(&db, |c| accounts::pick(c, project.choice()))?;
    let login = accounts::login(&db, &account)?;
    let folder = triage_folder(app, &project, true)?;
    let attachments = data_dir(app)?.join("attachments");
    let plugin = crate::plugin_dir(app);

    // From the database at each triage, so the list cannot drift from the project's contexts.
    let contexts = crate::context_map::section(app, &project)?;
    let mut rules = triage_rules(&me.body, &personas, &contexts, project.production);
    let names: Vec<&str> = personas.iter().map(|p| p.name.as_str()).chain([""]).collect();
    let mut schema = json!({
        "type": "object",
        "properties": {
            "name": { "type": "string" },
            "description": { "type": "string" },
            "files": { "type": "array", "items": { "type": "string" } },
            "approach": { "type": "string" },
            "persona": { "enum": names },
            "model": { "enum": tmux::MODELS },
            "model_reason": { "type": "string" },
            "size": { "enum": SIZES },
            "category": { "enum": CATEGORIES },
            "move_to": { "type": "string" },
            "nest_under": { "type": "integer" },
            "automerge": { "type": "boolean" },
            "automerge_reason": { "type": "string" },
            "clarify": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "question": { "type": "string" },
                        "header": { "type": "string" },
                        "options": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": { "label": { "type": "string" }, "description": { "type": "string" } },
                                "required": ["label", "description"],
                                "additionalProperties": false,
                            },
                        },
                        "multiSelect": { "type": "boolean" },
                    },
                    "required": ["question", "header", "options", "multiSelect"],
                    "additionalProperties": false,
                },
            },
        },
        "required": ["name", "description", "files", "approach", "persona", "model", "model_reason", "size", "category", "automerge", "automerge_reason"],
        "additionalProperties": false,
    });

    let github_is_set_up = can_run_on_github(app, &project, &item)?;
    ask_triager_for_location(&item, github_is_set_up, &mut rules, &mut schema);

    let message = message(app, &item);
    let transcript = sessions::records_dir(&home(app)?.join(".claude"), &folder).join(format!("{triager_session_id}.jsonl"));
    let schema = schema.to_string();
    let session = triager_session_id.to_string();
    let tools = me.tool_flag();
    // Starts the triager on its persona's model (Opus when it has none), or on tmux::MODELS[m] after a retry;
    // --fallback-model covers a busy model, and the models below it in order.
    let spawn = move |m: usize| {
        let mut cmd = Command::new("claude");
        cmd.current_dir(&folder)
            .args(["-p", "--session-id", &session, "--model", tmux::MODELS[m]])
            .args(["--output-format", "json", "--json-schema", &schema])
            .args(["--tools", &tools, "--permission-mode", "dontAsk", "--settings", &settings])
            .args(["--strict-mcp-config", "--disable-slash-commands", "--exclude-dynamic-system-prompt-sections"])
            .args(["--append-system-prompt", &rules])
            .arg("--plugin-dir")
            .arg(&plugin)
            .arg("--add-dir")
            .arg(&attachments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if m + 1 < tmux::MODELS.len() {
            cmd.args(["--fallback-model", &tmux::MODELS[m + 1..].join(",")]);
        }
        login.apply(&mut cmd);
        cmd.spawn().map_err(|e| format!("Could not start Claude Code: {e}"))
    };
    let own = if me.model.is_empty() { "opus" } else { me.model.as_str() };
    let first = tmux::MODELS.iter().position(|m| *m == own).unwrap_or(0);
    let mut child = spawn(first)?;
    let run = crate::system_runs::begin(app, personas::TRIAGER, &format!("T{id} in {}", project.name), triager_session_id);
    let app = app.clone();
    let triager_session_id = triager_session_id.to_string();
    // shortcut: a triager runs to its end even if its item is deleted meanwhile; its result is then dropped.
    std::thread::spawn(move || {
        let mut m = first;
        let result = loop {
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                let _ = stdin.write_all(message.as_bytes());
            }
            let out = child.wait_with_output();
            let result = out.map_err(|e| e.to_string()).and_then(|o| finish(&app, id, &triager_session_id, &o.stdout, &o.stderr));
            match result {
                Err(e) if m + 1 < tmux::MODELS.len() && model_unavailable(&e) => {
                    m += 1;
                    // The failed run's transcript holds the session id, which Claude Code refuses to reuse while it exists.
                    let _ = std::fs::remove_file(&transcript);
                    match spawn(m) {
                        Ok(c) => child = c,
                        Err(e) => break Err(e),
                    }
                }
                r => break r,
            }
        };
        save_usage(&app, id, "triager", &transcript);
        crate::system_runs::end(&app, run, result.as_ref().err().map(String::as_str));
        if let Err(e) = result {
            let save = || with_db(&app.state::<Db>(), |c| db::fail_triage(c, id, &triager_session_id, &e));
            if let Err(e) = save_failure(save, std::thread::sleep) {
                eprintln!("queue: item {id} shows as triaging until Harness restarts, as its triager's failure could not be saved: {e}");
            }
        }
        nudge();
    });
    Ok(())
}

/// At app start: runs the triager again on each item whose triager failed, once and one at a time, so a
/// triage that always fails stays failed with its Retry button.
pub fn retry_failed(app: &AppHandle) {
    let db = app.state::<Db>();
    let Ok(ids) = with_db(&db, db::failed_triages) else { return };
    for id in ids {
        // The user may have deleted or retried it since the list was read.
        if !with_db(&db, |c| db::queue_item(c, id)).is_ok_and(|i| i.state == "failed") {
            continue;
        }
        let session = uuid::Uuid::new_v4().to_string();
        if with_db(&db, |c| db::start_triage(c, id, &session, None)).is_err() || crate::commands::queue::start_triager(app, id, &session).is_err() {
            continue;
        }
        // The next starts once this triager has written its brief or failed, or the item was deleted or taken by a Retry.
        while with_db(&db, |c| db::queue_item(c, id)).is_ok_and(|i| i.state == "triaging" && i.triager_session_id.as_deref() == Some(session.as_str())) {
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

/// Whether a triager failed because its model cannot be used on this account (no access, or out of usage credits),
/// so the next model down should try.
pub(super) fn model_unavailable(error: &str) -> bool {
    let e = error.to_lowercase();
    ["out of usage credits", "switch to another model", "unrecognized_model", "not available", "do not have access", "don't have access", "may not have access"]
        .iter()
        .any(|p| e.contains(p))
}
