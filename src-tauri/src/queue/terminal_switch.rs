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

/// What an agent was doing just before a switch stops it.
#[derive(Default)]
pub(super) struct TurnState {
    /// Its last turn ended.
    pub(super) ended: bool,
    /// It waits for the user: an open request, or a question.
    pub(super) asking: bool,
    /// A command it runs in the background has not ended.
    pub(super) background_command: bool,
    /// Its item waits for its pull request's checks.
    pub(super) awaits_checks: bool,
    /// It wrote its report, so its work is done.
    pub(super) reported: bool,
}

/// Whether stopping an agent in state `turn` cuts its work off, so that it must be told to go on: it is mid-turn, or its
/// turn ended while its own background command still runs. One that waits for its pull request's checks goes on when
/// Harness sends their outcome, so a background command is no reason to tell it.
pub(super) fn is_cut_off(turn: &TurnState) -> bool {
    let at_work = !turn.ended || turn.background_command && !turn.awaits_checks;
    at_work && !turn.asking && !turn.reported
}

/// Whether the last turn of the agent in `pane` ended, from its outbox. The outbox of one that moved to a terminal is
/// older than the terminal, so there its session's records tell: the turn's end in the usage folder `usage`, or its
/// transcript in `records`, as an interrupted turn has no recorded end.
pub(super) fn has_turn_ended(pane: &str, usage: &Path, records: &Path, session: &str) -> bool {
    if crate::agent::is_json(pane) {
        return crate::agent::ended(pane);
    }
    crate::usage::turn_ended(usage, records, session)
        || !sessions::ends_mid_turn(&records.join(format!("{session}.jsonl")))
}

/// The state of `item`'s agent in `pane`, with its transcript `<session>.jsonl` in `records`.
fn read_turn_state(
    app: &AppHandle,
    item: &QueueItem,
    pane: &str,
    records: &Path,
    session: &str,
) -> Result<TurnState, String> {
    let (_, asking, asked, _) = sessions::turn(records, session);
    let asking = if crate::agent::is_json(pane) {
        let waiting = with_db(&app.state::<Db>(), |c| crate::agent::waiting(c, pane))?;
        json_asking(asking, asked.is_some(), waiting.is_some())
    } else {
        asking || tmux::prompting(pane).unwrap_or(false)
    };
    Ok(TurnState {
        ended: has_turn_ended(
            pane,
            &crate::commands::settings::usage_dir(app)?,
            records,
            session,
        ),
        asking,
        background_command: sessions::read_background_tasks(
            &records.join(format!("{session}.jsonl")),
        ),
        awaits_checks: item.state == "checks",
        reported: item.state == "working" && report_path(app, item.id)?.exists(),
    })
}

/// Stops item `id`'s JSON agent and resumes its session in a tmux session of the same name, so the user can work
/// in it directly, and returns its pane. One cut off mid-work is told so, and the messages it had not read are sent on
/// (`keep_unread_messages`). Its agent folder stays, for `back_to_json`.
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
        let mut command = resume_command(app, &item, session_id)?;
        let records = sessions::session_dir(
            &home(app)?.join(".claude"),
            &main_folder(app, project)?,
            session_id,
        );
        let cut_off = is_cut_off(&read_turn_state(app, &item, pane, &records, session_id)?);
        crate::agent::stop(pane)?;
        if crate::agent::alive(pane) {
            return Err("Its agent did not stop.".into());
        }
        keep_unread_messages(
            app,
            &item,
            pane,
            &records.join(format!("{session_id}.jsonl")),
        )?;
        let name = pane.strip_prefix(crate::agent::PREFIX).unwrap_or(pane);
        let login = accounts::login(&db, &account)?;
        save_launch(&data_dir(app)?, id, &command)?;
        if cut_off {
            command = add_first_message(&command, MOVED_TO_TERMINAL);
        }
        let terminal = tmux::start_worker(name, &main_folder(app, project)?, &login, &command)?;
        with_db(&db, |c| db::set_agent_pane(c, id, &terminal, "terminal"))?;
        opened = terminal;
        Ok(())
    })?;
    Ok(opened)
}

/// Closes item `id`'s terminal from `open_in_terminal` and resumes its session as its JSON agent again. As in
/// `open_in_terminal`, one cut off mid-work is told so, and the messages it had not read are sent on.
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
        let projects = with_db(&db, |c| db::list_projects(c, false))?;
        let project = projects
            .iter()
            .find(|p| p.id == item.project_id)
            .ok_or("This item's project no longer exists.")?;
        let records = sessions::session_dir(
            &home(app)?.join(".claude"),
            &main_folder(app, project)?,
            session_id,
        );
        let cut_off = is_cut_off(&read_turn_state(app, &item, pane, &records, session_id)?);
        let _ = tmux::kill_pane(pane);
        keep_unread_messages(
            app,
            &item,
            pane,
            &records.join(format!("{session_id}.jsonl")),
        )?;
        let handle = format!("{}{folder}", crate::agent::PREFIX);
        // Before the start, so an agent that does not start is one `restart_agents` starts again.
        if !with_db(&db, |c| db::set_agent_pane(c, id, &handle, "json"))? {
            return Err("Nothing runs for this item.".into());
        }
        resume(
            app,
            &projects,
            &item,
            &handle,
            session_id,
            &account,
            Some(cut_off.then_some(MOVED_FROM_TERMINAL)),
        )
    })
}
