//! Stopping a listed server.

use super::*;
use crate::{agent, home, servers};

/// Stops the server and removes it from the list; does nothing when it is no longer there.
pub(crate) fn stop(app: &AppHandle, id: i64) -> Result<(), String> {
    let db = app.state::<Db>();
    let Some(server) = with_db(&db, |c| db::server(c, id))? else { return Ok(()) };
    match &server.run_id {
        Some(run_id) => stop_on_runner(app, run_id, server.runner_address.as_deref())?,
        None => servers::end(&home(app)?, &server)?,
    }
    with_db(&db, |c| db::delete_server(c, id))
}

/// Has the runner stop its server, unless the run has ended and the server with it.
fn stop_on_runner(app: &AppHandle, run_id: &str, address: Option<&str>) -> Result<(), String> {
    let in_progress = agent::remote_agents().iter().any(|(_, _, run)| run.id == run_id && !run.ended);
    match address.and_then(port_of).filter(|_| in_progress) {
        Some(port) => app.state::<Remote>().runners.stop(run_id, port),
        None => Ok(()),
    }
}
