//! The app's use of its database, which one caller at a time holds.

use rusqlite::Connection;
use tokio::runtime::{Handle, RuntimeFlavor};

use crate::Db;

/// `harness_core::with_db`, for a caller that may be an async task. The runtime has a few threads for every task,
/// among them the phone's tunnels: a task that waits here first hands its thread's other tasks to another thread, so
/// a slow query never stops the phone's connection check.
pub(crate) fn with_db<T>(db: &Db, f: impl FnOnce(&Connection) -> Result<T, String>) -> Result<T, String> {
    let run = || harness_core::with_db(db, f);
    // A runtime of one thread, as in `#[tokio::test]`, has no other thread, and `block_in_place` panics there.
    match Handle::try_current() {
        Ok(runtime) if runtime.runtime_flavor() == RuntimeFlavor::MultiThread => tokio::task::block_in_place(run),
        _ => run(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::Duration;

    use super::*;

    fn database() -> Db {
        Mutex::new(Connection::open_in_memory().unwrap())
    }

    fn read_one(db: &Db) -> Result<i64, String> {
        with_db(db, |c| c.query_row("SELECT 1", [], |r| r.get(0)).map_err(|e| e.to_string()))
    }

    #[test]
    fn a_task_waiting_for_the_database_leaves_the_other_tasks_running() {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).build().unwrap();
        let db = Arc::new(database());
        let held = db.lock().unwrap();
        let (started, waits) = mpsc::channel();
        let waiting = runtime.spawn({
            let db = db.clone();
            async move {
                started.send(()).unwrap();
                read_one(&db)
            }
        });
        waits.recv().unwrap();
        let (answer, answered) = mpsc::channel();
        runtime.spawn(async move { answer.send(()).unwrap() });
        let other_task = answered.recv_timeout(Duration::from_secs(10));
        drop(held);
        assert_eq!(other_task, Ok(()));
        assert_eq!(runtime.block_on(waiting).unwrap(), Ok(1));
    }

    #[test]
    fn it_also_runs_outside_a_runtime_and_on_a_runtime_of_one_thread() {
        let db = database();
        assert_eq!(read_one(&db), Ok(1));
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        assert_eq!(runtime.block_on(async { read_one(&db) }), Ok(1));
    }
}
