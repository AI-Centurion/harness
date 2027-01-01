//! A rules update: the current default, when the user's own rules differ from it, waits for the user's choice. Opening
//! the conversation about it is not a choice; using the default, keeping their rules or saving a merged text is.

use std::path::Path;

use rusqlite::Connection;

use super::{is_past_default, save};
use crate::{db, tmux};

/// The setting holding the default the user last chose for (used it, kept their rules, or saved a merged text).
pub const CHOSEN_FOR: &str = "rules_update_chosen_for";
/// The setting holding the default the last rules conversation was opened for.
pub const TALK_FOR: &str = "rules_talk_for";
/// The setting holding that conversation's queue item id.
pub const TALK_ID: &str = "rules_talk_id";
/// The setting holding the rules as that conversation was shown them, so a save refuses rules changed since.
pub const RULES_SHOWN: &str = "rules_talk_shown";

/// What the user chose in the rules conversation (tools.rs `choose_rules`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulesChoice {
    UseDefault,
    KeepMine,
    /// A full text, usually the user's rules merged with parts of the default.
    Save(String),
    /// The rules the last save replaced.
    Restore,
}

/// Whether the current default waits for the user's choice: their saved rules are their own, not this or a past
/// default, and they have not chosen for it.
pub fn pending(c: &Connection) -> Result<bool, String> {
    let Some(saved) = db::get_setting(c, "rules")? else { return Ok(false) };
    let saved = saved.trim_end();
    let own = saved != tmux::DEFAULT_RULES.trim_end() && !is_past_default(saved);
    Ok(own && db::get_setting(c, CHOSEN_FOR)?.as_deref() != Some(tmux::DEFAULT_RULES))
}

/// Whether a conversation was already opened for the current default, so app start opens no other.
pub fn talk_opened(c: &Connection) -> Result<bool, String> {
    Ok(db::get_setting(c, TALK_FOR)?.as_deref() == Some(tmux::DEFAULT_RULES))
}

/// Records conversation `id` as the one about the current default.
pub fn record_talk(c: &Connection, id: i64) -> Result<(), String> {
    db::set_setting(c, TALK_FOR, tmux::DEFAULT_RULES)?;
    db::set_setting(c, TALK_ID, &id.to_string())
}

/// The conversation opened about the current default, while it is open; None once it is archived or was never opened.
pub fn open_talk(c: &Connection) -> Result<Option<db::QueueItem>, String> {
    if !talk_opened(c)? {
        return Ok(None);
    }
    let Some(id) = db::get_setting(c, TALK_ID)?.and_then(|v| v.parse::<i64>().ok()) else { return Ok(None) };
    Ok(db::queue_item(c, id).ok())
}

/// Carries out `choice`, saving under `dir`, and says what it did. Every choice but restoring ends the update.
pub fn choose(c: &Connection, dir: &Path, choice: RulesChoice) -> Result<String, String> {
    let ends_update = choice != RulesChoice::Restore;
    let done = carry_out(c, dir, choice)?;
    if ends_update {
        db::set_setting(c, CHOSEN_FOR, tmux::DEFAULT_RULES)?;
    }
    db::set_setting(c, RULES_SHOWN, &current(c)?)?;
    Ok(format!("{done} Agents started from now on get these rules; running agents keep their old ones."))
}

/// Saves what `choice` asks for. Only the rules conversation can use the default or save a text, and not once the
/// rules changed since it read them; restoring needs neither, as the rules it replaces become the previous ones.
fn carry_out(c: &Connection, dir: &Path, choice: RulesChoice) -> Result<&'static str, String> {
    match choice {
        RulesChoice::KeepMine => Ok("Kept your rules."),
        RulesChoice::UseDefault => save_unless_changed(c, dir, tmux::DEFAULT_RULES).map(|_| "Saved the new default as your rules."),
        RulesChoice::Save(text) if text.trim().is_empty() => Err("The rules text is empty.".into()),
        RulesChoice::Save(text) => save_unless_changed(c, dir, &text).map(|_| "Saved the rules."),
        RulesChoice::Restore => super::restore(c, dir).map(|_| "Restored the previous rules."),
    }
}

/// Saves `text` as the rules, unless they changed since the rules conversation read them.
fn save_unless_changed(c: &Connection, dir: &Path, text: &str) -> Result<(), String> {
    refuse_changed_rules(c)?;
    save(c, dir, text)
}

/// Refuses when the saved rules are not the ones the rules conversation was shown: changed in Settings since, or no
/// such conversation. Records the new ones as shown, so a second try, once the user agrees to a text made from them,
/// goes through.
fn refuse_changed_rules(c: &Connection) -> Result<(), String> {
    let now = current(c)?;
    match db::get_setting(c, RULES_SHOWN)? {
        Some(shown) if shown.trim_end() == now.trim_end() => Ok(()),
        Some(_) => {
            db::set_setting(c, RULES_SHOWN, &now)?;
            Err(format!("Nothing saved: the rules were changed in Settings since you read them. They are now:\n\n{now}"))
        }
        None => Err("Nothing saved: only the conversation Harness opens about a new default can save the rules.".into()),
    }
}

/// The saved rules, or the default when none are saved, as Settings shows them.
fn current(c: &Connection) -> Result<String, String> {
    Ok(db::get_setting(c, "rules")?.unwrap_or_else(|| tmux::DEFAULT_RULES.to_string()))
}
