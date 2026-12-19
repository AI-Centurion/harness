//! Which open and closed pull requests are unpinned.

use super::*;

/// The settings keys of the pull request page's pins: each a JSON list of the facts unpinned (hidden from the page,
/// still listed under Info), one for open pull requests and one for merged and closed ones. Unpinned ids are stored, so a
/// missing value pins everything and a fact added later starts pinned.
pub(super) const PR_PINS_OPEN: &str = "pr_pins_open";
pub(super) const PR_PINS_CLOSED: &str = "pr_pins_closed";

#[derive(serde::Serialize)]
pub(crate) struct PrPins {
    open_unpinned: Vec<String>,
    closed_unpinned: Vec<String>,
}

pub(super) fn read_unpinned(c: &Connection, key: &str) -> Result<Vec<String>, String> {
    Ok(db::get_setting(c, key)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

pub(super) fn read_pr_pins(c: &Connection) -> Result<PrPins, String> {
    Ok(PrPins {
        open_unpinned: read_unpinned(c, PR_PINS_OPEN)?,
        closed_unpinned: read_unpinned(c, PR_PINS_CLOSED)?,
    })
}

#[tauri::command(async)]
pub(crate) fn get_pr_pins(db: State<Db>) -> Result<PrPins, String> {
    with_db(&db, read_pr_pins)
}

/// Pins or unpins one fact for open pull requests, or with `closed` for merged and closed ones; saved at once, apart
/// from the rest of Settings. Returns both lists as saved.
#[tauri::command(async)]
pub(crate) fn set_pr_pins(
    db: State<Db>,
    closed: bool,
    id: String,
    pinned: bool,
) -> Result<PrPins, String> {
    let key = if closed { PR_PINS_CLOSED } else { PR_PINS_OPEN };
    with_db(&db, |c| {
        let mut unpinned = read_unpinned(c, key)?;
        unpinned.retain(|u| *u != id);
        if !pinned {
            unpinned.push(id);
        }
        db::set_setting(
            c,
            key,
            &serde_json::to_string(&unpinned).map_err(|e| e.to_string())?,
        )?;
        read_pr_pins(c)
    })
}
