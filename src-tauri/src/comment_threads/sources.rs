//! Where comment threads come from: the repositories and Jira projects added to the projects Harness shows, and
//! replying where a thread's comments are, as the user: on GitHub as the account `gh` is signed in as in the project's
//! folder, never the Harness GitHub App; on Jira as the connected account.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use harness_core::jira as jira_api;

use crate::db::{self, CommentThread, FoundItem};
use crate::{git, with_db, Db};

/// What a source found: each item with the Harness project it belongs to; None when the source is not connected.
type Found = Option<Vec<(String, FoundItem)>>;

/// Each repository (`owner/name`, lowercase) of the projects Harness shows, with the first project and folder it is in.
fn repositories(db: &Db) -> Result<HashMap<String, (String, PathBuf)>, String> {
    let mut repos = HashMap::new();
    for project in with_db(db, |c| db::visible_projects(c, false))? {
        for folder in &project.project_contexts {
            if let Some(repo) = git::origin_owner_name(Path::new(&folder.path)) {
                repos.entry(repo.to_lowercase()).or_insert_with(|| (project.id.clone(), PathBuf::from(&folder.path)));
            }
        }
    }
    Ok(repos)
}

/// The GitHub issues and pull requests updated since `since` that involve the user; none on the first look (no
/// `since`), and None while no project has a GitHub repository.
pub(super) fn github(db: &Db, since: Option<&str>) -> Result<Found, String> {
    let repos = repositories(db)?;
    let Some((_, cwd)) = repos.values().next() else { return Ok(None) };
    let Some(since) = since else { return Ok(Some(vec![])) };
    let names: HashSet<String> = repos.keys().cloned().collect();
    let found = git::involved_items(cwd, &names, since)?;
    Ok(Some(found.into_iter().filter_map(|item| Some((repos.get(&item.place.to_lowercase())?.0.clone(), item))).collect()))
}

/// The Jira issues updated since `since` that involve the user; none on the first look, and None while Jira is not
/// connected or no project has a Jira project.
pub(super) fn jira(db: &Db, since: Option<&str>) -> Result<Found, String> {
    let Some(account) = crate::jira::account(db)? else { return Ok(None) };
    let mut codes: HashMap<String, String> = HashMap::new();
    for project in with_db(db, |c| db::visible_projects(c, false))? {
        for jira_project in with_db(db, |c| db::jira_projects(c, &project.id, &account.site))? {
            codes.entry(jira_project.code).or_insert_with(|| project.id.clone());
        }
    }
    if codes.is_empty() {
        return Ok(None);
    }
    let Some(since) = since else { return Ok(Some(vec![])) };
    let login = crate::jira::login(db)?;
    let me = jira_api::my_account_id(&login)?;
    let found = jira_api::involved_issues(&login, &codes.keys().cloned().collect::<Vec<_>>(), since, &me)?;
    Ok(Some(found.into_iter().filter_map(|item| Some((codes.get(&item.place)?.clone(), item))).collect()))
}

/// Posts `text` as the user's comment on the item of thread `id`, then saves its comments as they are now, read.
pub fn reply(db: &Db, id: i64, text: &str) -> Result<(), String> {
    let thread = with_db(db, |c| db::comment_thread(c, id))?;
    let comments = if thread.source == db::JIRA {
        let login = crate::jira::login(db)?;
        jira_api::add_comment(&login, &thread.item, text)?;
        jira_api::issue_comments(&login, &thread.item, &jira_api::my_account_id(&login)?)?
    } else {
        let cwd = folder_of(db, &thread)?;
        git::post_comment(&cwd, &thread.place, &thread.item, text)?;
        git::thread_comments(&cwd, &thread.place, &thread.item, &thread.kind)?
    };
    let CommentThread { source, place, item, kind, title, url, project, .. } = thread;
    let found = FoundItem { source, place, item, kind, title, url, comments };
    with_db(db, |c| db::record_found_item(c, &project, &found, "").and_then(|_| db::read_comment_thread(c, id)))
}

/// A folder of the thread's repository, `gh` there signed in as the user: one of its project's, else any project's.
fn folder_of(db: &Db, thread: &CommentThread) -> Result<PathBuf, String> {
    let projects = with_db(db, |c| db::visible_projects(c, true))?;
    let mut folders = projects.iter().filter(|p| p.id == thread.project).chain(projects.iter().filter(|p| p.id != thread.project)).flat_map(|p| &p.project_contexts);
    let folder = folders.find(|f| git::origin_is(Path::new(&f.path), &thread.place));
    folder.map(|f| PathBuf::from(&f.path)).ok_or_else(|| format!("No project folder holds {}, so the reply cannot be posted.", thread.place))
}

#[cfg(test)]
mod tests;
