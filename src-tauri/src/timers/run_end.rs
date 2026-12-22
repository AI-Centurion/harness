//! A timer run's end: once its conversation's agent finishes its turn, the agent's last answer is saved with the run
//! and the conversation ends as its End button ends it, so it leaves the sidebar. Its transcript stays, so the run's
//! link still opens it.

use tauri::{AppHandle, Manager};

use crate::{db, queue, sessions, with_db, Db};

/// Ends conversation `item` when a timer run started it and its agent has finished its turn, saving its last answer
/// with the run first. Does nothing for any other conversation, or mid-turn.
pub fn end_finished_run(app: &AppHandle, item: &db::QueueItem) -> Result<(), String> {
    let db = app.state::<Db>();
    let Some(run) = with_db(&db, |c| db::run_for_item(c, item.id))? else {
        return Ok(());
    };
    let Some(answer) = finished_answer(app, item) else {
        return Ok(());
    };
    with_db(&db, |c| db::set_run_answer(c, run, &answer))?;
    crate::commands::terminals::end_conversation(app, item)
}

/// The last answer of run `run`'s agent, for a run without one saved: read from its conversation's transcript once its
/// turn has ended, and saved when the conversation has already ended (it ended before answers were saved).
pub fn unsaved_answer(app: &AppHandle, run: &db::TimerRun) -> Option<String> {
    let db = app.state::<Db>();
    let id = run.queue_item?;
    let item = with_db(&db, |c| {
        db::queue_item(c, id).or_else(|_| db::archived_item(c, id))
    })
    .ok()?;
    let answer = finished_answer(app, &item)?;
    if item.archived_at.is_some() {
        if let Err(e) = with_db(&db, |c| db::set_run_answer(c, run.id, &answer)) {
            eprintln!("timers: run {}: could not save its answer: {e}", run.id);
        }
    }
    Some(answer)
}

/// The last answer of `item`'s agent once its turn has ended; None mid-turn, before it answered, or with no transcript.
fn finished_answer(app: &AppHandle, item: &db::QueueItem) -> Option<String> {
    let path = queue::transcript_path(app, item)?;
    let (dir, session) = (path.parent()?, item.worker_session_id.as_deref()?);
    if sessions::in_turn(dir, session) {
        return None;
    }
    sessions::last_answer(&path)
}
