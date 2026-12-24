//! `harness-command item show <number> [--history] [--transcript]`: all Harness keeps about a queue item or a
//! conversation, of any project, live or archived, so an agent need not query the database or read Claude's session
//! files by hand. It only reads.

use super::*;
use crate::sessions;

/// What to show beside the item itself.
#[derive(Debug, PartialEq, Default, Clone, Copy)]
struct Extras {
    history: bool,
    transcript: bool,
}

pub fn item_show(args: &[String]) -> Result<String, String> {
    item_show_in(std::env::var("HOME").ok().as_deref(), args)
}

/// `item_show` with the home folder `home`, None when HOME is not set.
fn item_show_in(home: Option<&str>, args: &[String]) -> Result<String, String> {
    let (number, extras) = parse(args)?;
    let home = home.ok_or("HOME is not set.")?;
    let path = app_data(home).join("harness.db");
    let conn = db::open_read_only(&path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    show(&conn, home, number, extras)
}

/// The item's number, and the flags before or after it.
fn parse(args: &[String]) -> Result<(i64, Extras), String> {
    let usage = || crate::usage("item show");
    let (mut number, mut extras) = (None, Extras::default());
    for arg in args {
        match arg.as_str() {
            "--history" => extras.history = true,
            "--transcript" => extras.transcript = true,
            word if number.is_none() && !word.starts_with('-') => number = Some(item_number(word)?),
            _ => return Err(usage()),
        }
    }
    Ok((number.ok_or_else(usage)?, extras))
}

/// Item `number` as text: its facts one a line, then its text, brief and report, and the `extras`, each under a heading.
fn show(conn: &Connection, home: &str, number: i64, extras: Extras) -> Result<String, String> {
    let item = find_item(conn, number)?;
    let project = db::list_projects(conn, true)?.into_iter().find(|p| p.id == item.project_id).map_or(item.project_id.clone(), |p| p.name);
    let mut parts = vec![facts(&item, &project), section("Text", &text(&item)), section("Brief", &brief(home, &item)?)];
    parts.push(section("Report", item.worker_report.as_deref().unwrap_or("None.")));
    if extras.history {
        parts.push(section("History", &history(conn, number)?));
    }
    if extras.transcript {
        parts.extend(transcripts(conn, home, &item)?);
    }
    Ok(parts.join("\n\n"))
}

/// Item `number`, live or archived.
fn find_item(conn: &Connection, number: i64) -> Result<db::QueueItem, String> {
    match db::item_is_archived(conn, number)? {
        Some(true) => db::archived_item(conn, number),
        Some(false) => db::queue_item(conn, number),
        None => Err(format!("There is no queue item or conversation {number}. Check the number: it is the one in the item's link or on its row in Harness.")),
    }
}

fn section(heading: &str, text: &str) -> String {
    format!("# {heading}\n\n{}", text.trim())
}

/// The item's title, project, state, times, branch and pull request, one a line.
fn facts(item: &db::QueueItem, project: &str) -> String {
    let what = if item.state == "talking" { "Conversation" } else { "Item" };
    let mut lines = vec![
        format!("{what} {}: {}", item.id, db::item_title(item.description.as_deref(), &item.text)),
        format!("Project: {project}"),
        format!("State: {}", state(item)),
        format!("Created: {}", item.created_at),
    ];
    if let Some(error) = &item.error {
        lines.push(format!("Error: {error}"));
    }
    if let Some(branch) = &item.branch {
        lines.push(format!("Branch: {branch}"));
    }
    lines.push(format!("Pull request: {}", pull_request(item)));
    lines.join("\n")
}

/// The item's state as the database names it, after when and how it was archived if it was.
fn state(item: &db::QueueItem) -> String {
    match &item.archived_at {
        Some(at) if item.deleted => format!("discarded {at}, was {}", item.state),
        Some(at) => format!("archived {at}, was {}", item.state),
        None => item.state.clone(),
    }
}

fn pull_request(item: &db::QueueItem) -> String {
    match (item.pr_number, &item.pr_url) {
        (Some(number), Some(url)) => format!("#{number} {url}"),
        (Some(number), None) => format!("#{number}{}", item.pr_folder.as_ref().map_or(String::new(), |f| format!(" of the repository in {f}"))),
        (None, Some(url)) => url.clone(),
        (None, None) => "none".into(),
    }
}

/// The item's text, with the files of the images pasted into it.
fn text(item: &db::QueueItem) -> String {
    let images = item.images.iter().map(|path| format!("Image: {path}"));
    std::iter::once(item.text.clone()).chain(images).collect::<Vec<_>>().join("\n")
}

/// The item's brief file, or why there is none.
fn brief(home: &str, item: &db::QueueItem) -> Result<String, String> {
    let path = brief_path(home, item.id);
    match std::fs::read_to_string(&path) {
        Ok(brief) => Ok(brief),
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Could not read {}: {e}", path.display())),
        Err(_) if item.state != "talking" && item.archived_at.is_some() => Ok("None: Harness deletes an item's brief when it archives the item. The worker was sent it, so --transcript shows it.".into()),
        Err(_) => Ok("None.".into()),
    }
}

/// The item's notes and renames, oldest first, as its page in Harness lists them.
fn history(conn: &Connection, number: i64) -> Result<String, String> {
    let line = |e: &db::HistoryEntry| match e.kind.as_str() {
        "renamed" => format!("{} Renamed. It was titled: {}", e.at, e.text),
        _ => format!("{} {}", e.at, e.text),
    };
    let entries = db::queue_history(conn, number)?;
    Ok(if entries.is_empty() { "No notes or renames.".into() } else { entries.iter().map(line).collect::<Vec<_>>().join("\n") })
}

/// What was said in each of the item's sessions, each under a heading with its role and id.
fn transcripts(conn: &Connection, home: &str, item: &db::QueueItem) -> Result<Vec<String>, String> {
    let sessions = item_sessions(conn, item)?;
    if sessions.is_empty() {
        return Ok(vec![section("Transcript", "No session has run for it.")]);
    }
    Ok(sessions.iter().map(|(role, id)| section(&format!("Transcript of {role} session {id}"), &transcript(&Path::new(home).join(".claude"), id))).collect())
}

/// Each session of the item with its role: the recorded ones, then those it holds now, which may not be recorded yet.
fn item_sessions(conn: &Connection, item: &db::QueueItem) -> Result<Vec<(String, String)>, String> {
    let mut sessions = db::recorded_sessions(conn, item.id)?;
    let worker = if item.state == "talking" { "conversation" } else { "worker" };
    for (role, id) in [("triager", &item.triager_session_id), (worker, &item.worker_session_id)] {
        let Some(id) = id.as_ref().filter(|id| !id.is_empty()) else { continue };
        if !sessions.iter().any(|(_, s)| s == id) {
            sessions.push((role.into(), id.clone()));
        }
    }
    Ok(sessions)
}

/// What was said in session `id`, whose file is in Claude's folder `claude`, or why it cannot be shown.
fn transcript(claude: &Path, id: &str) -> String {
    let path = sessions::session_dir(claude, "", id).join(format!("{id}.jsonl"));
    match std::fs::read(&path) {
        Ok(jsonl) => {
            let said = sessions::conversation_text(&String::from_utf8_lossy(&jsonl));
            let said = if said.is_empty() { "Nothing was said in it.".into() } else { said };
            format!("Messages only; the tool calls are in {}.\n\n{said}", path.display())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => format!("Its session file is gone: no folder in {} has {id}.jsonl. Claude Code deletes old ones.", claude.join("projects").display()),
        Err(e) => format!("Could not read {}: {e}", path.display()),
    }
}

#[cfg(test)]
mod tests;
