//! Watching the commands agents started on GitHub (harness-core run_on_github.rs): saves how each run ended, and
//! leaves the agent one message with the results of everything it started together.

use harness_core::run_on_github::{read_result, results_message};
use rusqlite::Connection;

use super::*;

const PAUSE: Duration = Duration::from_secs(15);

pub fn watch_github_runs(app: AppHandle) {
    std::thread::spawn(move || loop {
        if let Err(e) = look_at_github_runs(&app) {
            eprintln!("runs on GitHub: {e}");
        }
        std::thread::sleep(PAUSE);
    });
}

fn look_at_github_runs(app: &AppHandle) -> Result<(), String> {
    let (db, folder) = (app.state::<Db>(), home(app)?);
    for run in with_db(&db, db::unfinished_github_runs)? {
        if let Some(result) = read_result(&folder, &run) {
            with_db(&db, |c| {
                db::finish_github_run(c, run.started.run_id, &result)
            })?;
        }
    }
    with_db(&db, report_github_runs)
}

/// Leaves the results of each request that has them all for its agent, or in the item's history when the agent has
/// ended.
pub(super) fn report_github_runs(conn: &Connection) -> Result<(), String> {
    for request in db::github_runs_to_report(conn)?.chunk_by(|a, b| a.request_id == b.request_id) {
        let (item_id, message) = (request[0].item_id, results_message(request));
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
        match db::queue_item(&tx, item_id) {
            Ok(item) if gets_messages(&item) => {
                db::add_pending_message(&tx, item_id, &message, true).map(drop)?
            }
            Ok(_) => db::add_queue_note(&tx, item_id, &message)?,
            Err(e) => eprintln!("runs on GitHub: item {item_id}: {e}; dropped its results."),
        }
        db::set_github_request_reported(&tx, request[0].request_id)?;
        tx.commit().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Whether `delivery` would post a message to `item`'s agent, now or later.
fn gets_messages(item: &QueueItem) -> bool {
    delivery(Some(item), &HashSet::new(), false) != Delivery::Drop
}
