//! Where an item's worker runs: the question that recommends a place, and the line of the item's text that keeps the
//! answer, read and written.

use super::*;
use serde_json::{json, Value};
use sessions::{Ask, Choice};

/// The start of the line in an item's text that says where its worker runs.
const WORKER_LOCATION: &str = "Worker location";
/// The header of the question that asks for it; AskUserQuestion takes at most 12 characters.
const HEADER: &str = "Runs on";
pub(super) const ON_GITHUB: &str = "GitHub";
pub(super) const ON_MAC: &str = "Mac";
const TRIAGE_WORKER_LOCATION: &str =
    prompts::text(include_str!("../../../prompts/triage-worker-location.md"));

/// Whether item text `text` sends its worker to GitHub: its last `Worker location: …` line says GitHub. Markdown
/// around it does not count.
pub(super) fn runs_on_github(text: &str) -> bool {
    location_line(text).is_some_and(|value| value.starts_with("github"))
}

/// The place item text `text` names in its last `Worker location: …` line, in lower case.
pub(super) fn location_line(text: &str) -> Option<String> {
    text.lines().rev().find_map(line_location)
}

/// The place `line` names, in lower case, when it is a `Worker location: …` line.
fn line_location(line: &str) -> Option<String> {
    let bare = |s: &str| {
        s.trim_matches(|c: char| c.is_whitespace() || "*_-.".contains(c))
            .to_ascii_lowercase()
    };
    let (key, value) = line.split_once(':')?;
    (bare(key) == WORKER_LOCATION.to_ascii_lowercase()).then(|| bare(value))
}

/// `text` with its last `Worker location: …` line saying `location`, or with that line added at the end when it has
/// none. The UI shows the same change before it is saved (src/util/workerLocation.ts).
pub(super) fn with_worker_location(text: &str, location: &str) -> String {
    let line = format!("{WORKER_LOCATION}: {location}");
    let mut lines: Vec<&str> = text.split('\n').collect();
    match lines.iter().rposition(|l| line_location(l).is_some()) {
        Some(last) => {
            lines[last] = &line;
            lines.join("\n")
        }
        None => format!("{}\n\n{line}", text.trim_end())
            .trim_start()
            .to_string(),
    }
}

/// Sets where item `id`'s worker will run, `GitHub` or `Mac`; refused once a worker has started, and for GitHub when
/// the item cannot run there.
pub fn set_worker_location(app: &AppHandle, id: i64, location: &str) -> Result<(), String> {
    if ![ON_GITHUB, ON_MAC].contains(&location) {
        return Err(format!("There is no worker location named {location}."));
    }
    // A start reads the text long before it marks the item as working, so a change must wait for it to end.
    let _starting = STARTING.lock().unwrap_or_else(|e| e.into_inner());
    let db = app.state::<Db>();
    if location == ON_GITHUB {
        let item = with_db(&db, |c| db::queue_item(c, id))?;
        let projects = with_db(&db, |c| db::list_projects(c, true))?;
        let project = projects
            .iter()
            .find(|p| p.id == item.project_id)
            .ok_or("This item's project no longer exists.")?;
        check_ready(
            app,
            &item,
            Path::new(&repository_folder(app, project, &item)?),
        )?;
    }
    let saved = with_db(&db, |c| {
        db::set_text_before_start(
            c,
            id,
            &with_worker_location(&db::queue_item(c, id)?.text, location),
        )
    })?;
    if !saved {
        return Err(
            "A worker has already started on this ticket, so where it runs can't change.".into(),
        );
    }
    Ok(())
}

/// Asks `item`'s triager whether anything stops it running on GitHub, to recommend a place, and to name any doubt about
/// that place or its automerge answer, so Harness writes each answer without one itself (`answers_automatically`), when its worker
/// could run there (`github_is_set_up`): adds to its `rules` and its output `schema`. Asked too when the item's text names a place,
/// which a blocker overrides. An item on several pull requests runs on the Mac.
pub(super) fn ask_triager_for_location(
    item: &QueueItem,
    github_is_set_up: bool,
    rules: &mut String,
    schema: &mut Value,
) {
    if !github_is_set_up || item.merged_prs.len() > 1 {
        return;
    }
    rules.push_str(&format!("\n{TRIAGE_WORKER_LOCATION}\n"));
    schema["properties"]["github_blocker"] = json!({ "type": "string" });
    schema["properties"]["worker_location"] = json!({ "enum": [ON_GITHUB, ON_MAC] });
    schema["properties"]["worker_location_reason"] = json!({ "type": "string" });
    schema["properties"]["location_doubt"] = json!({ "type": "string" });
    schema["properties"]["automerge_doubt"] = json!({ "type": "string" });
    if let Some(required) = schema["required"].as_array_mut() {
        required.extend([
            json!("github_blocker"),
            json!("worker_location"),
            json!("worker_location_reason"),
            json!("location_doubt"),
            json!("automerge_doubt"),
        ]);
    }
}

/// `clarify` with the question of where the worker runs, when the triager's output `brief` recommends a place, the
/// item could run on either, and its `text` does not say where: the user may have chosen while it was triaged, or
/// Harness answered itself (`with_automatic_answers`).
pub(super) fn settle_worker_location(text: &str, brief: &Value, mut clarify: Vec<Ask>) -> Vec<Ask> {
    clarify.retain(|a| !a.header.trim().eq_ignore_ascii_case(HEADER));
    let github_is_blocked = !brief["github_blocker"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .is_empty();
    if github_is_blocked || location_line(text).is_some() {
        return clarify;
    }
    if let Some(recommended) = brief["worker_location"].as_str() {
        let reason = brief["worker_location_reason"]
            .as_str()
            .unwrap_or_default()
            .trim();
        clarify.push(location_question(recommended == ON_GITHUB, reason));
    }
    clarify
}

/// Changes item `id`'s text to say Mac when it says GitHub, for an item that cannot run there. A worker may have started
/// on it before: one that failed on GitHub is triaged again.
pub(super) fn keep_off_github(conn: &rusqlite::Connection, id: i64) -> Result<(), String> {
    let text = db::queue_item(conn, id)?.text;
    if !runs_on_github(&text) {
        return Ok(());
    }
    db::set_queue_text(conn, id, &with_worker_location(&text, ON_MAC))
}

/// The question, its recommended option first, described by the triager's `reason`.
pub(super) fn location_question(recommend_github: bool, reason: &str) -> Ask {
    let choice = |label: &str, plain: &str, recommended: bool| Choice {
        label: if recommended {
            format!("{label} (Recommended)")
        } else {
            label.to_string()
        },
        description: if recommended && !reason.is_empty() {
            reason.to_string()
        } else {
            plain.to_string()
        },
    };
    let github = choice(ON_GITHUB, "The worker runs on a GitHub Actions runner, with no secrets and none of the Mac's apps or files.", recommend_github);
    let mac = choice(
        "This Mac",
        "The worker runs on this Mac.",
        !recommend_github,
    );
    Ask {
        question: "Where should this item's worker run?".into(),
        header: HEADER.into(),
        options: if recommend_github {
            vec![github, mac]
        } else {
            vec![mac, github]
        },
        multi_select: false,
    }
}
