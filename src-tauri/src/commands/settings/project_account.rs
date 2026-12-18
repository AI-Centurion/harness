//! Choosing the account, or Automatic, that a project's sessions run on.

use super::*;

/// Puts the project on Automatic (`account` is `accounts::AUTO`), or turns Automatic off for it and puts it on the main
/// login (`account` empty) or a saved account, saving both in one step (see `apply_account`).
#[tauri::command(async)]
pub(crate) fn set_project_account(
    app: AppHandle,
    db: State<Db>,
    id: String,
    account: String,
) -> Result<(), String> {
    set_project_account_in(&db, id, account, |project, save| {
        apply_account(&app, project, save)
    })
}

/// `set_project_account` with `apply_account` passed in as `apply`, so tests can run it without the app.
pub(super) fn set_project_account_in(
    db: &Db,
    id: String,
    account: String,
    apply: impl FnOnce(&db::Project, &dyn Fn(&Connection) -> Result<(), String>) -> Result<(), String>,
) -> Result<(), String> {
    let auto = account == accounts::AUTO;
    if !auto {
        refuse_unsaved_account(db, &account)?;
    }
    let mut project = find_project(db, &id)?;
    project.automatic = auto;
    if !auto {
        project.account = Some(account.clone()).filter(|a| !a.is_empty());
    }
    apply(&project, &|c| save_account_choice(c, &id, &account, auto))
}

/// Refuses an account name that is not saved; empty, the main login, is always allowed.
pub(super) fn refuse_unsaved_account(db: &Db, account: &str) -> Result<(), String> {
    if !account.is_empty() && !with_db(db, accounts::names)?.iter().any(|a| a == account) {
        return Err(format!("There is no saved account named {account}."));
    }
    Ok(())
}

/// The project with `id`, archived ones included.
pub(super) fn find_project(db: &Db, id: &str) -> Result<db::Project, String> {
    let projects = with_db(db, |c| db::list_projects(c, true))?;
    projects
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("No project with id {id}."))
}

/// Saves the project's Automatic switch and, when it is off, its account (empty for the main login).
pub(super) fn save_account_choice(
    c: &Connection,
    id: &str,
    account: &str,
    auto: bool,
) -> Result<(), String> {
    if !auto {
        db::set_setting(c, &db::account_key(id), account)?;
    }
    db::set_setting(c, &db::automatic_key(id), if auto { "1" } else { "0" })
}

/// Turns Automatic on or off for this project alone, over the app-wide switch.
#[tauri::command(async)]
pub(crate) fn set_project_automatic(
    app: AppHandle,
    db: State<Db>,
    id: String,
    on: bool,
) -> Result<(), String> {
    let projects = with_db(&db, |c| db::list_projects(c, true))?;
    let mut project = projects
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("No project with id {id}."))?;
    project.automatic = on;
    apply_account(&app, &project, |c| {
        db::set_setting(c, &db::automatic_key(&id), if on { "1" } else { "0" })
    })
}

/// The app-wide Automatic switch, for every project without its own.
#[tauri::command(async)]
pub(crate) fn set_automatic(db: State<Db>, on: bool) -> Result<(), String> {
    with_db(&db, |c| db::set_setting(c, db::AUTOMATIC, &on.to_string()))
}

/// The Trim prompts switch: whether Claude sessions send their requests through the prompt-trimming proxy (proxy.rs).
#[tauri::command(async)]
pub(crate) fn set_trim_prompts(db: State<Db>, on: bool) -> Result<(), String> {
    with_db(&db, |c| harness_core::proxy::set_enabled(c, on))
}

/// Saves with `save` the account settings `project` already holds, once the account that now applies has its token or
/// API key.
/// Workers and conversations take the account when they start; on Automatic, `queue::move_off_limits` moves them
/// when it reaches a usage limit.
pub(super) fn apply_account(
    app: &AppHandle,
    project: &db::Project,
    save: impl FnOnce(&Connection) -> Result<(), String>,
) -> Result<(), String> {
    let db = app.state::<Db>();
    let now_on = with_db(&db, |c| accounts::pick(c, project.choice()))?;
    // Read before anything changes, so a missing token leaves the project as it was.
    accounts::direct_login(&db, &now_on)?;
    with_db(&db, save)
}
