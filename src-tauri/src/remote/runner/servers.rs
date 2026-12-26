//! The servers a runner lists, and the way the rest of the app reaches them: a connection to one, or stopping it.
//! Only a server the runner has listed can be reached.

use std::collections::HashMap;

use serde_json::json;
use tokio::io::DuplexStream;
use tokio::sync::oneshot;

use super::*;
use crate::db::{ListingRun, RunnerServer};
use crate::servers;

const MOST_SERVERS: usize = 50;
const MOST_ADDRESS_CHARS: usize = 2000;
/// How long a runner that is connecting again is waited for.
const RECONNECT_WITHIN: Duration = Duration::from_secs(10);

/// What the app asks of a runner's tunnel.
pub(super) enum Ask {
    Connect { port: u16, reply: oneshot::Sender<Result<DuplexStream, String>> },
    Stop { port: u16 },
}

/// The runners connected now, by run.
#[derive(Default)]
pub(crate) struct ConnectedRunners(Mutex<HashMap<String, mpsc::Sender<Ask>>>);

/// Keeps a runner among the connected ones while its tunnel is open.
pub(super) struct Connected {
    app: AppHandle,
    run_id: String,
    asks: mpsc::Sender<Ask>,
}

impl Connected {
    pub(super) fn new(app: &AppHandle, run_id: &str) -> (Self, mpsc::Receiver<Ask>) {
        let (asks, asked) = mpsc::channel(64);
        app.state::<Remote>().runners.lock().insert(run_id.into(), asks.clone());
        (Connected { app: app.clone(), run_id: run_id.into(), asks }, asked)
    }
}

impl Drop for Connected {
    fn drop(&mut self) {
        let remote = self.app.state::<Remote>();
        let mut runners = remote.runners.lock();
        // A newer connection of the same run may have taken its place.
        if runners.get(&self.run_id).is_some_and(|asks| asks.same_channel(&self.asks)) {
            runners.remove(&self.run_id);
        }
    }
}

impl ConnectedRunners {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, mpsc::Sender<Ask>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn asks(&self, run_id: &str) -> Option<mpsc::Sender<Ask>> {
        self.lock().get(run_id).cloned()
    }

    /// `asks`, waiting a while for a runner that lost its connection.
    async fn asks_soon(&self, run_id: &str) -> Result<mpsc::Sender<Ask>, String> {
        let until = Instant::now() + RECONNECT_WITHIN;
        loop {
            if let Some(asks) = self.asks(run_id) {
                return Ok(asks);
            }
            if Instant::now() >= until {
                return Err(NOT_CONNECTED.into());
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// A connection to the server run `run_id` lists at `port`.
    pub(crate) async fn connect(&self, run_id: &str, port: u16) -> Result<DuplexStream, String> {
        let (reply, answer) = oneshot::channel();
        self.asks_soon(run_id).await?.send(Ask::Connect { port, reply }).await.map_err(|_| NOT_CONNECTED)?;
        answer.await.map_err(|_| NOT_CONNECTED)?
    }

    /// Has run `run_id` stop the server it lists at `port`.
    pub(crate) fn stop(&self, run_id: &str, port: u16) -> Result<(), String> {
        self.asks(run_id).ok_or(NOT_CONNECTED)?.try_send(Ask::Stop { port }).map_err(|_| NOT_CONNECTED.into())
    }
}

const NOT_CONNECTED: &str = "The GitHub runner is not connected to this Mac right now. Try again in a moment.";

/// The servers in a runner's message, or why they cannot be taken.
pub(super) fn read_list(header: &serde_json::Value) -> Result<Vec<RunnerServer>, &'static str> {
    #[derive(serde::Deserialize)]
    struct Listed {
        name: String,
        address: String,
        path: String,
        running: bool,
    }
    const UNREADABLE: &str = "The runner's list of servers could not be read.";
    let listed: Vec<Listed> = serde_json::from_value(header["servers"].clone()).map_err(|_| UNREADABLE)?;
    let fine = |s: &Listed| {
        let launch = servers::Launch { name: &s.name, url: &s.address, command: "-", user_facing: true, wait: false, database: None };
        servers::check_launch(&launch).is_ok() && port_of(&s.address).is_some() && s.path.starts_with('/') && s.path.len() <= MOST_ADDRESS_CHARS && !s.path.contains(|c: char| c.is_whitespace() || c.is_control())
    };
    if listed.len() > MOST_SERVERS || !listed.iter().all(fine) {
        return Err(UNREADABLE);
    }
    Ok(listed.into_iter().map(|s| RunnerServer { name: s.name, address: s.address, path: s.path, running: s.running }).collect())
}

/// The port of a runner server's address: `http://localhost:<port>` or `https://localhost:<port>`, and nothing else.
pub(crate) fn port_of(address: &str) -> Option<u16> {
    let port = address.strip_prefix("http://localhost:").or_else(|| address.strip_prefix("https://localhost:"))?;
    port.parse().ok().filter(|p| *p != 0 && port.bytes().all(|b| b.is_ascii_digit()))
}

/// Keeps what the runner of the agent with handle `handle` lists with the project's servers.
pub(super) fn save(app: &AppHandle, handle: &str, run_id: &str, listed: &[RunnerServer]) -> Result<(), String> {
    let proxy_port = if listed.is_empty() { 0 } else { crate::server_pages::port(app)? };
    with_db(&app.state::<Db>(), |c| {
        let Some(item) = db::pane_item(c, handle)?.map(|id| db::queue_item(c, id)).transpose()? else { return Ok(()) };
        let run = ListingRun { project: &item.project_id, item: item.id, branch: item.branch.as_deref(), run_id, proxy_port };
        db::save_runner_servers(c, &run, listed)
    })
}

pub(super) fn stop_message(port: u16) -> Msg {
    Msg::new(json!({ "op": "stop server", "port": port }), [])
}
