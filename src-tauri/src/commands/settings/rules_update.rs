//! The rules update (rules.rs): whether it waits for the user, opening its conversation, and the user's choice, which
//! the conversation's agent saves with the `choose_rules` tool.

use super::*;
use crate::rules::RulesChoice;

/// Whether the current default of the rules waits for the user's choice, for the sidebar's notice.
#[tauri::command(async)]
pub(crate) fn rules_update_pending(db: State<Db>) -> Result<bool, String> {
    with_db(&db, rules::pending)
}

/// The conversation about the waiting rules update: the one opened for it while it is open, else a new one.
#[tauri::command(async)]
pub(crate) fn open_rules_update(app: AppHandle, db: State<Db>) -> Result<db::QueueItem, String> {
    let (open, project) = with_db(&db, |c| {
        if !rules::pending(c)? {
            return Err("No rules update is waiting.".to_string());
        }
        Ok((rules::open_talk(c)?, rules::talk_project(c)))
    })?;
    if let Some(item) = open {
        return Ok(item);
    }
    let project = project.ok_or("Add a project first: the conversation about the rules opens in one.")?;
    let text = with_db(&db, rules::talk_message)?;
    start_rules_talk(&app, &project, &text)
}

/// Starts the conversation about the current default in `project`, with `text` as its first message, and records it.
pub(crate) fn start_rules_talk(app: &AppHandle, project: &str, text: &str) -> Result<db::QueueItem, String> {
    let item = queue::start_conversation(app, project, text, &[], None, Some("chat"))?;
    with_db(&app.state::<Db>(), |c| rules::record_talk(c, item.id))?;
    Ok(item)
}

/// Carries out the user's choice about the rules: `default`, `keep`, `save` with their full text in `rules`, or
/// `restore`.
#[tauri::command(async)]
pub(crate) fn choose_rules(app: AppHandle, db: State<Db>, choice: String, rules: Option<String>) -> Result<String, String> {
    let choice = match (choice.as_str(), rules) {
        ("default", _) => RulesChoice::UseDefault,
        ("keep", _) => RulesChoice::KeepMine,
        ("save", Some(text)) => RulesChoice::Save(text),
        ("save", None) => return Err("Give the full text of the rules to save.".into()),
        ("restore", _) => RulesChoice::Restore,
        (other, _) => return Err(format!("There is no choice called {other}.")),
    };
    let dir = data_dir(&app)?;
    with_db(&db, |c| rules::choose(c, &dir, choice))
}
