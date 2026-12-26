//! A worker's report, launch command and rules files.

use super::*;

pub(super) fn report_path(app: &AppHandle, id: i64) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("queue-reports").join(format!("{id}.md")))
}

/// Removes the files a worker's start wrote for item `id`: its rules and its launch command.
pub fn remove_worker_files(app: &AppHandle, id: i64) {
    if let Ok(data) = data_dir(app) {
        let _ = std::fs::remove_file(data.join(format!("worker-rules-{id}.md")));
        let _ = std::fs::remove_file(data.join(format!("launch-{id}.sh")));
    }
}

/// Saves the command line item `id`'s `claude` was last started or resumed with, for its Raw prompt tab (`raw_prompt`).
pub(super) fn save_launch(data: &Path, id: i64, command: &str) -> Result<(), String> {
    std::fs::write(data.join(format!("launch-{id}.sh")), format!("{command}\n")).map_err(|e| format!("Could not save the launch command: {e}"))
}

/// What the Raw prompt tab shows of an agent's start.
#[derive(serde::Serialize, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RawPrompt {
    /// Its first request before and after trimming, from the proxy's copies.
    Copies(PromptDiff),
    /// No copies: why, and what it was started with, rebuilt from the files Claude Code reads.
    NoCopies { reason: String, text: String },
}

/// What item `id`'s agent was started with: its first request before and after the proxy trimmed it (`prompt_diff`)
/// when the proxy saved copies, else why it saved none and the files Claude Code reads, in the order it sends them.
pub fn raw_prompt(app: &AppHandle, id: i64) -> Result<RawPrompt, String> {
    let db = app.state::<Db>();
    let item = with_db(&db, |c| db::queue_item(c, id))?;
    let data = data_dir(app)?;
    let session = item.worker_session_id.as_deref();
    if let Some(session) = session {
        let sources = agent_sources(app, &item)?.texts;
        if let Some(diff) = prompt_diff(&data, session, &sources) {
            return Ok(RawPrompt::Copies(diff));
        }
    }
    let projects = with_db(&db, |c| db::list_projects(c, true))?;
    let project = projects.iter().find(|p| p.id == item.project_id).ok_or("This project no longer exists.")?;
    let folder = main_folder(app, project)?;
    let run = item.worker_pane.as_deref().and_then(crate::agent::remote_run);
    let reason = no_copies_reason(session.is_some(), github_trim_setting(run.as_ref().map(|r| &r.launch), &item.text));
    Ok(RawPrompt::NoCopies { reason, text: prompt_sections(&home(app)?, &data, id, item_persona(&item), &folder, session) })
}

/// The launch field that tells a runner whether to trim the agent's prompts; a launch from before runners trimmed
/// them has none.
pub const TRIM_PROMPTS_FIELD: &str = "trimPrompts";

/// None for an agent on this Mac, else the `TRIM_PROMPTS_FIELD` its runner was given: that of `launch`, its run's, or
/// None when the run is gone and only the item's `text` says it ran on GitHub.
pub(super) fn github_trim_setting(launch: Option<&Value>, text: &str) -> Option<Option<bool>> {
    match launch {
        Some(launch) => Some(launch[TRIM_PROMPTS_FIELD].as_bool()),
        None => runs_on_github(text).then_some(None),
    }
}

/// Why an agent has no copies of its first request. `started` says whether it has a session; `github` is its
/// `github_trim_setting`.
pub(super) fn no_copies_reason(started: bool, github: Option<Option<bool>>) -> String {
    let reason = match github {
        _ if !started => "This agent has not started a session yet, so it has sent no first request.",
        None => "The proxy saved no copy of this session's first request: it started with Trim prompts off, on a DeepSeek account, or in an older version of Harness.",
        Some(None) => "This agent ran on a GitHub runner before Harness trimmed prompts there, so no copies of its first request were kept.",
        Some(Some(false)) => "This agent ran on a GitHub runner with Trim prompts off, so its first request went out as it was and no copies were kept.",
        Some(Some(true)) => "The GitHub runner has sent back no copies of this agent's first request: they come once it has sent that request, and none come when the runner could not start the proxy, which it notes in the agent's errors.",
    };
    reason.to_string()
}

/// `raw_prompt`'s text: each source under a heading that names its file. `folder` is where `claude` runs.
pub(super) fn prompt_sections(home: &Path, data: &Path, id: i64, persona: Option<&str>, folder: &str, session: Option<&str>) -> String {
    let mut out = String::new();
    let mut add = |name: &str, text: Option<String>| {
        if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            out += &format!("===== {name} =====\n\n{}\n\n", t.trim_end());
        }
    };
    let read = |p: &Path| std::fs::read_to_string(p).ok();
    let launch = data.join(format!("launch-{id}.sh"));
    add(&format!("Command line: {}", launch.display()), read(&launch));
    let rules = data.join(format!("worker-rules-{id}.md"));
    add(&format!("--append-system-prompt-file: {}", rules.display()), read(&rules));
    if let Some(p) = persona.filter(|p| !p.is_empty()) {
        let agents = data.join(crate::commands::settings::AGENTS_FILE);
        let prompt = read(&agents).and_then(|a| serde_json::from_str::<serde_json::Value>(&a).ok()).and_then(|a| a[p]["prompt"].as_str().map(String::from));
        add(&format!("--agent {p}: {}", agents.display()), prompt);
    }
    for f in instruction_files(home, folder) {
        add(&f.to_string_lossy(), read(&f));
    }
    let claude = home.join(".claude");
    let records = sessions::records_dir(&claude, folder);
    let memory = records.join("memory/MEMORY.md");
    add(&memory.to_string_lossy(), read(&memory));
    if let Some(s) = session {
        let transcript = records.join(format!("{s}.jsonl"));
        add(&format!("First message: {}", transcript.display()), read(&transcript).and_then(|t| first_message(&t)));
    }
    out
}

/// The instruction files Claude Code reads when it starts in `folder`, in the order it sends them, whether or not each
/// exists: the user's `~/.claude/CLAUDE.md` and `~/.claude/rules/*.md`, then the CLAUDE.md files of the folder and of
/// each folder above it, the top one first, then the folder's `.claude/rules/*.md`. Those in subfolders, which it reads
/// only when it works there, are not among them.
pub(super) fn instruction_files(home: &Path, folder: &str) -> Vec<PathBuf> {
    let md = |dir: &Path| {
        let mut f: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "md")).collect();
        f.sort();
        f
    };
    let claude = home.join(".claude");
    let mut files = vec![claude.join("CLAUDE.md")];
    files.extend(md(&claude.join("rules")));
    let mut dirs: Vec<&Path> = Path::new(folder).ancestors().collect();
    dirs.reverse();
    for d in dirs {
        files.extend([d.join("CLAUDE.md"), d.join(".claude/CLAUDE.md"), d.join("CLAUDE.local.md")]);
    }
    files.extend(md(&Path::new(folder).join(".claude/rules")));
    files
}

/// The text of the first user message in a transcript's JSONL.
pub(super) fn first_message(jsonl: &str) -> Option<String> {
    jsonl.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).filter(|r| r["type"] == "user").find_map(|r| {
        let c = &r["message"]["content"];
        c.as_str().map(String::from).or_else(|| c.as_array()?.iter().find_map(|b| b["text"].as_str().map(String::from)))
    })
}
