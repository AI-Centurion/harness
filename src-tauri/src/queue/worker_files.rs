//! A worker's report, launch command and rules files.

use super::*;

pub(super) fn report_path(app: &AppHandle, id: i64) -> Result<PathBuf, String> {
    Ok(data_dir(app)?
        .join("queue-reports")
        .join(format!("{id}.md")))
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
    std::fs::write(data.join(format!("launch-{id}.sh")), format!("{command}\n"))
        .map_err(|e| format!("Could not save the launch command: {e}"))
}

/// Markdown of what item `id`'s agent was started with: the diff of its first request before and after the proxy
/// trimmed it (`prompt_diff`) when the proxy saved one, else the files Claude Code reads, in the order it sends them.
pub fn raw_prompt(app: &AppHandle, id: i64) -> Result<String, String> {
    let db = app.state::<Db>();
    let item = with_db(&db, |c| db::queue_item(c, id))?;
    let data = data_dir(app)?;
    if let Some(diff) = item
        .worker_session_id
        .as_deref()
        .and_then(|s| prompt_diff(&data, s))
    {
        return Ok(diff);
    }
    let projects = with_db(&db, |c| db::list_projects(c, true))?;
    let project = projects
        .iter()
        .find(|p| p.id == item.project_id)
        .ok_or("This project no longer exists.")?;
    let folder = main_folder(app, project)?;
    let persona = if item.kind.as_deref() == Some("conversation") {
        Some(conversation_persona(item.persona.as_deref()))
    } else {
        item.persona.as_deref()
    };
    Ok(uncaptured(&prompt_sections(
        &home(app)?,
        &data,
        id,
        persona,
        &folder,
        item.worker_session_id.as_deref(),
    )))
}

/// `sections` as markdown, under a note that the proxy saved no copy of the session's first request.
pub(super) fn uncaptured(sections: &str) -> String {
    let note = "The proxy saved no copy of this session's first request: Trim prompts was off, or the session started \
                before copies were saved. This is rebuilt from the files Claude Code reads.";
    format!(
        "{note}\n\n{}",
        fenced(
            "text",
            &sections.lines().map(String::from).collect::<Vec<_>>()
        )
    )
}

/// `raw_prompt`'s text: each source under a heading that names its file. `folder` is where `claude` runs.
pub(super) fn prompt_sections(
    home: &Path,
    data: &Path,
    id: i64,
    persona: Option<&str>,
    folder: &str,
    session: Option<&str>,
) -> String {
    let mut out = String::new();
    let mut add = |name: &str, text: Option<String>| {
        if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            out += &format!("===== {name} =====\n\n{}\n\n", t.trim_end());
        }
    };
    let read = |p: &Path| std::fs::read_to_string(p).ok();
    let md = |dir: &Path| {
        let mut f: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "md"))
            .collect();
        f.sort();
        f
    };
    let launch = data.join(format!("launch-{id}.sh"));
    add(
        &format!("Command line: {}", launch.display()),
        read(&launch),
    );
    let rules = data.join(format!("worker-rules-{id}.md"));
    add(
        &format!("--append-system-prompt-file: {}", rules.display()),
        read(&rules),
    );
    if let Some(p) = persona.filter(|p| !p.is_empty()) {
        let agents = data.join(crate::commands::settings::AGENTS_FILE);
        let prompt = read(&agents)
            .and_then(|a| serde_json::from_str::<serde_json::Value>(&a).ok())
            .and_then(|a| a[p]["prompt"].as_str().map(String::from));
        add(&format!("--agent {p}: {}", agents.display()), prompt);
    }
    let claude = home.join(".claude");
    let user = claude.join("CLAUDE.md");
    add(&user.to_string_lossy(), read(&user));
    for f in md(&claude.join("rules")) {
        add(&f.to_string_lossy(), read(&f));
    }
    // Claude Code reads the CLAUDE.md files of the folder it runs in and of each folder above it, the top one first.
    let mut dirs: Vec<&Path> = Path::new(folder).ancestors().collect();
    dirs.reverse();
    for d in &dirs {
        for f in [
            d.join("CLAUDE.md"),
            d.join(".claude/CLAUDE.md"),
            d.join("CLAUDE.local.md"),
        ] {
            add(&f.to_string_lossy(), read(&f));
        }
    }
    for f in md(&Path::new(folder).join(".claude/rules")) {
        add(&f.to_string_lossy(), read(&f));
    }
    let records = sessions::records_dir(&claude, folder);
    let memory = records.join("memory/MEMORY.md");
    add(&memory.to_string_lossy(), read(&memory));
    if let Some(s) = session {
        let transcript = records.join(format!("{s}.jsonl"));
        add(
            &format!("First message: {}", transcript.display()),
            read(&transcript).and_then(|t| first_message(&t)),
        );
    }
    out
}

/// The text of the first user message in a transcript's JSONL.
pub(super) fn first_message(jsonl: &str) -> Option<String> {
    jsonl
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|r| r["type"] == "user")
        .find_map(|r| {
            let c = &r["message"]["content"];
            c.as_str().map(String::from).or_else(|| {
                c.as_array()?
                    .iter()
                    .find_map(|b| b["text"].as_str().map(String::from))
            })
        })
}
