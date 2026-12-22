//! The watcher's look at each queue item on every step.

use super::*;

/// Starts triagers for the items added from outside the app, then looks at each item: reads a worker's report, ends a
/// conversation whose pane closed or whose timer run answered, follows a pull request's checks.
pub(super) fn check_items(app: &AppHandle, live: &HashSet<String>) -> Result<(), String> {
    let db = app.state::<Db>();
    // Cleanup items a conversation added from outside the app (main.rs `queue_cleanup`) wait here for a triager.
    for id in with_db(&db, db::untriaged)? {
        let session = uuid::Uuid::new_v4().to_string();
        with_db(&db, |c| db::start_triage(c, id, &session, None))?;
        crate::commands::queue::start_triager(app, id, &session)?;
    }
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    let claude = home(app)?.join(".claude");
    for item in with_db(&db, db::all_queue_items)? {
        if let Err(e) = note_question(app, &claude, &projects, &item) {
            eprintln!("queue: item {}: {e}", item.id);
        }
        // Mid-switch between a terminal and JSON, its pane is neither.
        if switching(item.id) {
            continue;
        }
        match item.state.as_str() {
            "working" => check_worker(app, &projects, &item, live)?,
            // A conversation whose pane closed has ended.
            "talking"
                if !item.worker_pane.as_ref().is_some_and(|p| live.contains(p))
                    && !STARTING_TALKS
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .contains(&item.id) =>
            {
                remove_worker_files(app, item.id);
                record_usage(app, &item);
                with_db(&db, |c| db::archive_queue_item(c, item.id, false))?;
            }
            "talking" => {
                if let Err(e) = note_conversation_branch(app, &item) {
                    eprintln!("queue: conversation {}: {e}", item.id);
                }
                if let Err(e) = crate::timers::end_finished_run(app, &item) {
                    eprintln!(
                        "queue: conversation {}: could not end its timer run: {e}",
                        item.id
                    );
                }
            }
            "checks" | "review" => {
                if let Err(e) = check_pr(app, &projects, &item, live) {
                    eprintln!("queue: item {}: {e}", item.id);
                }
            }
            _ => {}
        }
    }
    Ok(())
}
