//! The sidebar's collapsed groups, expanded Work rows, seen marks and Work group switch.

use super::*;

/// Names of the session panel's collapsed groups, shared by the Mac's window and the phone; None when never saved.
#[tauri::command(async)]
pub(crate) fn get_collapsed_groups(db: State<Db>) -> Result<Option<Vec<String>>, String> {
    let saved = with_db(&db, |c| db::get_setting(c, "collapsed_groups"))?;
    saved.map(|v| serde_json::from_str(&v).map_err(|e| e.to_string())).transpose()
}

/// Stored as a JSON array of strings under `collapsed_groups`.
#[tauri::command(async)]
pub(crate) fn save_collapsed_groups(db: State<Db>, groups: Vec<String>) -> Result<(), String> {
    check_collapsed_groups(&groups)?;
    let value = serde_json::to_string(&groups).map_err(|e| e.to_string())?;
    with_db(&db, |c| db::set_setting(c, "collapsed_groups", &value))
}

/// No count limit: each project adds up to 9 entries (see seedCollapsed in App.tsx), and a cap made saves fail.
pub(super) fn check_collapsed_groups(groups: &[String]) -> Result<(), String> {
    if groups.iter().any(|g| g.is_empty() || g.len() > 100) {
        return Err("Each group name must be 1 to 100 bytes.".into());
    }
    Ok(())
}

const EXPANDED_WORK_ROWS: &str = "expanded_work_rows";

/// The Work group's rows that show what is under them, shared by the Mac's window and the phone: a pull request with its
/// agents and an agent with its working tree, named as in expandedWorkRows.ts.
#[tauri::command(async)]
pub(crate) fn get_expanded_work_rows(db: State<Db>) -> Result<Vec<String>, String> {
    with_db(&db, expanded_work_rows)
}

/// Adds or removes one row under the database lock, so two devices saving at once each keep the other's rows.
#[tauri::command(async)]
pub(crate) fn save_expanded_work_row(db: State<Db>, row: String, expanded: bool) -> Result<(), String> {
    with_db(&db, |c| set_work_row_expanded(c, row, expanded))
}

pub(super) fn expanded_work_rows(c: &rusqlite::Connection) -> Result<Vec<String>, String> {
    let saved = db::get_setting(c, EXPANDED_WORK_ROWS)?;
    saved.map_or(Ok(Vec::new()), |v| serde_json::from_str(&v).map_err(|e| e.to_string()))
}

pub(super) fn set_work_row_expanded(c: &rusqlite::Connection, row: String, expanded: bool) -> Result<(), String> {
    // A pull request's row holds its repository's path.
    if row.is_empty() || row.len() > 2000 {
        return Err("A row's name must be 1 to 2000 bytes.".into());
    }
    let mut rows = expanded_work_rows(c)?;
    rows.retain(|r| *r != row);
    if expanded {
        rows.push(row);
    }
    db::set_setting(c, EXPANDED_WORK_ROWS, &serde_json::to_string(&rows).map_err(|e| e.to_string())?)
}

/// What the user last saw of each thing that can turn blue (`unreadKey` → rank, see `seen` in App.tsx), shared by
/// the Mac's window and the phone; None when never saved.
#[tauri::command(async)]
pub(crate) fn get_seen(db: State<Db>) -> Result<Option<std::collections::BTreeMap<String, i8>>, String> {
    let saved = with_db(&db, |c| db::get_setting(c, "seen"))?;
    saved.map(|v| serde_json::from_str(&v).map_err(|e| e.to_string())).transpose()
}

/// Merges the changed entries into the map stored under `seen`, under the database lock, so two devices saving at
/// once each keep the other's entries.
#[tauri::command(async)]
pub(crate) fn save_seen(db: State<Db>, changed: std::collections::BTreeMap<String, i8>) -> Result<(), String> {
    check_seen(&changed)?;
    with_db(&db, |c| {
        let mut seen: std::collections::BTreeMap<String, i8> = match db::get_setting(c, "seen")? {
            Some(v) => serde_json::from_str(&v).map_err(|e| e.to_string())?,
            None => Default::default(),
        };
        seen.extend(changed);
        db::set_setting(c, "seen", &serde_json::to_string(&seen).map_err(|e| e.to_string())?)
    })
}

/// A key holds a session id, a tmux session or an agent name; ranks run 0 to 3 (itemRank in queue.tsx), and -1 marks
/// a key whose rank fell before it was opened (UNOPENED in useWaiting.ts).
pub(super) fn check_seen(changed: &std::collections::BTreeMap<String, i8>) -> Result<(), String> {
    if changed.iter().any(|(k, &r)| k.is_empty() || k.len() > 1000 || !(-1..=3).contains(&r)) {
        return Err("Each seen key must be 1 to 1000 bytes, and each rank -1 to 3.".into());
    }
    Ok(())
}

/// The Work group switch: the sidebar shows Work in place of Pull requests, Agents and Working trees.
#[tauri::command(async)]
pub(crate) fn set_work_view(db: State<Db>, on: bool) -> Result<(), String> {
    with_db(&db, |c| db::set_setting(c, WORK_VIEW, &on.to_string()))
}
