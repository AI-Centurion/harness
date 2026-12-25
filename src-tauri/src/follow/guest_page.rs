//! Which of the presenter's pages an invited person may see: only those that they could open themselves.

use rusqlite::Connection;
use serde_json::Value;

use crate::db::shared;
use crate::guest::{inside, item_project, project_folders};

/// The parts of a page and of its main area a guest can have. A page with anything else is not shown to them, so a
/// part added later stays hidden until it is listed here.
const PAGE_PARTS: &[&str] = &["project", "view", "brief", "showBrief", "archived", "navOpen", "queueOpen"];
const VIEW_PARTS: &[&str] = &["session", "label", "pr", "cwd", "branch", "file", "from", "issue", "ticketIssue", "metrics"];

/// Whether guest `login` may see `page` in chat `chat`. `worktrees` as for `guest::check`.
pub(super) fn may_see(c: &Connection, login: &str, chat: i64, page: &Value, worktrees: impl Fn(Vec<String>) -> Vec<String>) -> Result<bool, String> {
    if !only_parts(page, PAGE_PARTS) {
        return Ok(false);
    }
    let Some(project) = page["project"].as_str() else {
        return Ok(["view", "brief", "archived"].iter().all(|part| page[*part].is_null()));
    };
    if !shared::guest_may_reach(c, login, chat, project)? {
        return Ok(false);
    }
    for part in ["brief", "archived"] {
        if !page[part].is_null() && !item_is_in(c, &page[part], project)? {
            return Ok(false);
        }
    }
    view_is_in(c, &page["view"], project, worktrees)
}

/// Whether a part of the screen about `project` (as `ScreenState::project`) may be shown to guest `login`.
pub(super) fn may_see_part(c: &Connection, login: &str, chat: i64, project: Option<&str>) -> Result<bool, String> {
    project.map_or(Ok(true), |p| shared::guest_may_reach(c, login, chat, p))
}

fn only_parts(value: &Value, parts: &[&str]) -> bool {
    value.as_object().is_some_and(|o| o.iter().all(|(name, v)| parts.contains(&name.as_str()) || v.is_null()))
}

fn item_is_in(c: &Connection, id: &Value, project: &str) -> Result<bool, String> {
    let Some(id) = id.as_i64() else { return Ok(false) };
    Ok(item_project(c, id)?.as_deref() == Some(project))
}

fn view_is_in(c: &Connection, view: &Value, project: &str, worktrees: impl Fn(Vec<String>) -> Vec<String>) -> Result<bool, String> {
    if view.is_null() {
        return Ok(true);
    }
    if !only_parts(view, VIEW_PARTS) {
        return Ok(false);
    }
    if !view["ticketIssue"].is_null() {
        return item_is_in(c, &view["ticketIssue"], project);
    }
    let in_repository = !view["pr"].is_null() || !view["issue"].is_null() || !view["branch"].is_null();
    if in_repository {
        let Some(cwd) = view["cwd"].as_str() else { return Ok(false) };
        return Ok(inside(cwd, &worktrees(project_folders(c, &[project.to_string()])?)));
    }
    // A file outside a branch is read from the disk, and a session shows a terminal: neither is open to guests.
    Ok(view["file"].is_null() && (view["metrics"] == true || view["session"] == "project"))
}
