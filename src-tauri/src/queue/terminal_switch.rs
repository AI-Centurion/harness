//! Switching an agent between a terminal and `claude -p`.

use super::*;

/// Items switching between a JSON agent and a terminal (`open_in_terminal`, `back_to_json`), and until when: the
/// queue leaves them alone meanwhile, and a second switch waits.
pub(super) static SWITCHING: LazyLock<Mutex<HashMap<i64, Instant>>> =
    LazyLock::new(Default::default);

/// How long after a switch the queue leaves the item alone, while its new pane or process starts.
pub(super) const SWITCH_SETTLE: Duration = Duration::from_secs(10);

pub(super) fn switching(id: i64) -> bool {
    SWITCHING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&id)
        .is_some_and(|t| *t > Instant::now())
}

/// Runs `switch` for item `id` unless a switch of it is running or just ran; see `SWITCHING`.
pub(super) fn guard_switch(
    id: i64,
    switch: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    {
        let mut map = SWITCHING.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if map.get(&id).is_some_and(|t| *t > now) {
            return Err("It is already switching; try again in a few seconds.".into());
        }
        // Until the switch ends: no step, restart or account move touches it.
        map.insert(id, now + Duration::from_secs(3600));
    }
    let result = switch();
    SWITCHING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id, Instant::now() + SWITCH_SETTLE);
    nudge();
    result
}

/// Stops item `id`'s JSON agent and resumes its session in a tmux session of the same name, so the user can work
/// in it directly, and returns its pane. Its agent folder stays, for `back_to_json`.
pub fn open_in_terminal(app: &AppHandle, id: i64) -> Result<String, String> {
    let mut opened = String::new();
    guard_switch(id, || {
        let db = app.state::<Db>();
        let item = with_db(&db, |c| db::queue_item(c, id))?;
        let (Some(pane), Some(session_id)) = (
            item.worker_pane.as_deref(),
            item.worker_session_id.as_deref(),
        ) else {
            return Err("Nothing runs for this item.".into());
        };
        if !crate::agent::is_json(pane) {
            return Err("It already runs in a terminal.".into());
        }
        let projects = with_db(&db, |c| db::list_projects(c, false))?;
        let project = projects
            .iter()
            .find(|p| p.id == item.project_id)
            .ok_or("This item's project no longer exists.")?;
        let account = crate::agent::account(pane).unwrap_or_else(|| accounts::MAIN.into());
        let command = resume_command(app, &item, session_id)?;
        crate::agent::stop(pane)?;
        if crate::agent::alive(pane) {
            return Err("Its agent did not stop.".into());
        }
        let name = pane.strip_prefix(crate::agent::PREFIX).unwrap_or(pane);
        let login = accounts::login(&db, &account)?;
        save_launch(&data_dir(app)?, id, &command)?;
        let terminal = tmux::start_worker(name, &main_folder(app, project)?, &login, &command)?;
        with_db(&db, |c| db::set_agent_pane(c, id, &terminal, "terminal"))?;
        opened = terminal;
        Ok(())
    })?;
    Ok(opened)
}

/// Closes item `id`'s terminal from `open_in_terminal` and resumes its session as its JSON agent again.
pub fn back_to_json(app: &AppHandle, id: i64) -> Result<(), String> {
    guard_switch(id, || {
        let db = app.state::<Db>();
        let item = with_db(&db, |c| db::queue_item(c, id))?;
        let (Some(pane), Some(session_id), Some(folder)) = (
            item.worker_pane.as_deref(),
            item.worker_session_id.as_deref(),
            item.agent_folder.as_deref(),
        ) else {
            return Err("This item has no agent to go back to.".into());
        };
        if crate::agent::is_json(pane) {
            return Err("It already runs without a terminal.".into());
        }
        let account = tmux::pane_session(pane)
            .and_then(|s| tmux::account(&s))
            .unwrap_or_else(|| accounts::MAIN.into());
        let _ = tmux::kill_pane(pane);
        let handle = format!("{}{folder}", crate::agent::PREFIX);
        let projects = with_db(&db, |c| db::list_projects(c, false))?;
        resume(
            app,
            &projects,
            &item,
            &handle,
            session_id,
            &account,
            Some(None),
        )?;
        with_db(&db, |c| db::set_agent_pane(c, id, &handle, "json")).map(drop)
    })
}
