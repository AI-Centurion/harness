//! The text of a pane, for a chat's Claude (tools/chat.rs `summarise_pane`, `search_pane` and `read_pull_request`):
//! a task, an archived task, a pull request or a project's metrics. The text is read here from the pane's kind and
//! key, never taken from a window; tools/chat.rs checks the pane is in the chat's projects first.

use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::commands::prs;
use crate::db::{self, QueueItem};
use crate::{with_db, Db};

/// The longest text a pane gives, in bytes; a longer one stops there and says so.
const MAX_SNAPSHOT: usize = 256 * 1024;

/// What a pane shows, as text for Claude, and its address on the web, where there is one.
#[derive(Debug, PartialEq)]
pub(crate) struct Snapshot {
    pub text: String,
    pub link: Option<String>,
}

/// The pane `kind` `key` names, read as the pane reads it.
pub(crate) fn snapshot(app: &AppHandle, kind: &str, key: &str) -> Result<Snapshot, String> {
    let db = app.state::<Db>();
    let snap = match kind {
        "brief" | "archived" => with_db(&db, |c| {
            item_snapshot(c, kind, key, &|id| crate::queue::brief(app, id))
        }),
        "pr" => pr_snapshot(app, key),
        "metrics" => with_db(&db, |c| metrics_snapshot(c, key)),
        _ => Err(format!("Harness cannot read a {kind} pane.")),
    }?;
    Ok(Snapshot {
        text: capped(snap.text),
        ..snap
    })
}

/// `text`, cut at `MAX_SNAPSHOT` bytes with a line saying so.
pub(crate) fn capped(mut text: String) -> String {
    if text.len() <= MAX_SNAPSHOT {
        return text;
    }
    let mut end = MAX_SNAPSHOT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text + "\n\n[Cut here: the rest is longer than Harness gives.]"
}

/// The queue item a `brief` (in the queue) or `archived` key names, with its ticket from `brief`.
fn item_snapshot(
    c: &rusqlite::Connection,
    kind: &str,
    key: &str,
    brief: &dyn Fn(i64) -> String,
) -> Result<Snapshot, String> {
    let id: i64 = key
        .parse()
        .map_err(|_| format!("{key} is not a queue item."))?;
    let item = if kind == "archived" {
        db::archived_item(c, id)?
    } else {
        db::queue_item(c, id)?
    };
    Ok(Snapshot {
        text: item_text(&item, &brief(id)),
        link: Some(format!("{}{id}", crate::queue::QUEUE_LINK)),
    })
}

/// A queue item as its pane shows it: its title and state, what was asked for, the changes asked for, the worker's
/// report and the ticket, each where there is one.
pub(super) fn item_text(item: &QueueItem, brief: &str) -> String {
    let mut out = format!(
        "# {}\n\nState: {}",
        db::item_title(item.description.as_deref(), &item.text),
        item.state
    );
    let parts = [
        ("What was asked for", Some(item.text.as_str())),
        ("Changes asked for", item.note.as_deref()),
        ("The worker's report", item.worker_report.as_deref()),
        ("Ticket", Some(brief)),
    ];
    for (title, text) in parts {
        if let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) {
            out += &format!("\n\n## {title}\n\n{text}");
        }
    }
    out
}

/// A `pr` key: the folder `gh` reads the pull request in, then `#` and its number.
fn pr_key(key: &str) -> Result<(&str, u32), String> {
    key.rsplit_once('#')
        .and_then(|(cwd, n)| Some((cwd, n.parse().ok()?)))
        .ok_or_else(|| format!("{key} is not a pull request."))
}

/// The pull request a `pr` key names: its saved view, as the pane opens with, else fetched from GitHub.
fn pr_snapshot(app: &AppHandle, key: &str) -> Result<Snapshot, String> {
    let (cwd, number) = pr_key(key)?;
    let pr = match prs::saved_pull_request_diff(app.state::<Db>(), cwd.into(), number)? {
        Some(pr) => pr,
        None => prs::fetch_pr_view(app, cwd, number)?,
    };
    Ok(Snapshot {
        text: pr_text(&pr),
        link: pr["url"].as_str().map(String::from),
    })
}

/// A pull request's view as text: its title, address, state, branches and description, then its diff.
pub(super) fn pr_text(pr: &Value) -> String {
    let s = |k: &str| pr[k].as_str().unwrap_or_default();
    let mut out = format!(
        "# {} (#{})\n\n{}\n\nState: {}",
        s("title"),
        pr["number"],
        s("url"),
        s("state")
    );
    out += &format!("\nMerges {} into {}", s("headRefName"), s("baseRefName"));
    if !s("body").trim().is_empty() {
        out += &format!("\n\n## Description\n\n{}", s("body").trim());
    }
    out + "\n\n## Changes\n\n" + &files_text(&pr["files"])
}

/// The diff of `files`, as `git::parse_diff` gives them: each file's header and lines, and how many were left out.
pub(super) fn files_text(files: &Value) -> String {
    let files = files.as_array().map_or(&[][..], Vec::as_slice);
    if files.is_empty() {
        return "No changes.".into();
    }
    files.iter().map(file_text).collect::<Vec<_>>().join("\n\n")
}

/// One file of a diff, as `git::parse_diff` gives it: its header, then its lines.
fn file_text(f: &Value) -> String {
    let (path, from) = (
        f["path"].as_str().unwrap_or_default(),
        f["from"].as_str().unwrap_or_default(),
    );
    let mut out = match f["status"].as_str().unwrap_or_default() {
        "renamed" => format!("### {from} → {path}"),
        "" => format!("### {path}"),
        status => format!("### {path} ({status})"),
    };
    if f["binary"] == true {
        return out + "\n\nA binary file.";
    }
    let lines: Vec<&str> = f["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| l["text"].as_str())
        .collect();
    out += &format!("\n\n```diff\n{}\n```", lines.join("\n"));
    match f["left"].as_u64().unwrap_or(0) {
        0 => out,
        n => out + &format!("\n\n{n} more lines not shown."),
    }
}

/// A project's metrics, with no filters: every archived item's figures.
fn metrics_snapshot(c: &rusqlite::Connection, project: &str) -> Result<Snapshot, String> {
    let metrics = db::project_metrics(c, project, &db::MetricFilters::default())?;
    Ok(Snapshot {
        text: metrics_text(&metrics),
        link: None,
    })
}

/// `metrics` as JSON, said to cover every archived item.
pub(super) fn metrics_text(metrics: &db::Metrics) -> String {
    format!(
        "The project's metrics, over every archived item, as JSON:\n\n```json\n{}\n```",
        serde_json::to_string_pretty(metrics).unwrap_or_default()
    )
}

#[cfg(test)]
mod tests;
