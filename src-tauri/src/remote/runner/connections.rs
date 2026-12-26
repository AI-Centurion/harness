//! The connections this Mac opens to a runner's servers, each on a stream of the tunnel (github-runner/connections.js is
//! the runner's side). Each side sends at most `WINDOW` bytes past what the other says it has taken, so a page that reads
//! slowly holds up its own connection only. A runner opens none: a message on a stream this Mac did not open closes the
//! tunnel.

use std::collections::HashMap;

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, ReadHalf, WriteHalf};
use tokio::sync::Semaphore;

use super::wire::FILES;
use super::*;

const WINDOW: usize = 512 * 1024;
const TAKEN_EVERY: usize = WINDOW / 4;
const PART: usize = 32 * 1024;

/// What a connection's tasks give the tunnel to send: a message on the stream, or its end.
pub(super) type Leaving = (u32, Option<Msg>);

struct Connection {
    /// What the runner sent, for the task that writes it to the page's end. Dropped as the stream ends.
    to_page: mpsc::UnboundedSender<Vec<u8>>,
    /// How many more bytes this Mac may send.
    may_send: Arc<Semaphore>,
    /// How many more bytes the runner may send.
    may_get: Arc<Mutex<usize>>,
}

pub(super) struct Connections {
    open: HashMap<u32, Connection>,
    /// The next stream to open.
    next: u32,
    leaving: mpsc::Sender<Leaving>,
}

impl Connections {
    pub(super) fn new(leaving: mpsc::Sender<Leaving>) -> Self {
        Connections { open: HashMap::new(), next: FILES + 1, leaving }
    }

    /// Opens a stream for a new connection: its number, and the end a page's request is written to.
    pub(super) fn open(&mut self) -> (u32, DuplexStream) {
        let stream = self.next;
        self.next += 1;
        let (page, ours) = tokio::io::duplex(WINDOW);
        let (from_page, to_page) = tokio::io::split(ours);
        let (send, receive) = mpsc::unbounded_channel();
        let connection = Connection { to_page: send, may_send: Arc::new(Semaphore::new(WINDOW)), may_get: Arc::new(Mutex::new(WINDOW)) };
        tokio::spawn(carry_from_page(stream, from_page, connection.may_send.clone(), self.leaving.clone()));
        tokio::spawn(carry_to_page(stream, receive, to_page, connection.may_get.clone(), self.leaving.clone()));
        self.open.insert(stream, connection);
        (stream, page)
    }

    /// Whether `stream` is still open; forgets it when `ends`. What a closed stream's tasks still send is dropped.
    pub(super) fn sends(&mut self, stream: u32, ends: bool) -> bool {
        if ends { self.open.remove(&stream).is_some() } else { self.open.contains_key(&stream) }
    }

    /// Acts on the runner's message on `stream`. An error closes the tunnel.
    pub(super) fn arrived(&mut self, stream: u32, msg: Option<Msg>, end: bool) -> Result<(), &'static str> {
        if stream >= self.next {
            return Err("A runner may not open a connection.");
        }
        // It may have closed on this side with messages still on their way.
        let Some(connection) = self.open.get(&stream) else { return Ok(()) };
        if let Some(msg) = msg {
            connection.take(msg)?;
        }
        if end {
            self.open.remove(&stream);
        }
        Ok(())
    }
}

impl Connection {
    fn take(&self, msg: Msg) -> Result<(), &'static str> {
        if msg.header["op"] == "taken" {
            let bytes = msg.header["bytes"].as_u64().unwrap_or_default() as usize;
            if bytes.saturating_add(self.may_send.available_permits()) > WINDOW {
                return Err("A runner took more than it was sent.");
            }
            self.may_send.add_permits(bytes);
        }
        if msg.header["op"] == "data" {
            let mut may_get = self.may_get.lock().unwrap_or_else(|e| e.into_inner());
            *may_get = may_get.checked_sub(msg.body.len()).ok_or("A runner sent more than it may.")?;
            // Its reader may have gone; the stream's end is then on its way to the runner.
            let _ = self.to_page.send(msg.body);
        }
        Ok(())
    }
}

/// Sends what the page's end writes, as the runner takes it, then ends the stream.
async fn carry_from_page(stream: u32, mut page: ReadHalf<DuplexStream>, may_send: Arc<Semaphore>, leaving: mpsc::Sender<Leaving>) {
    let mut part = vec![0; PART];
    while let Ok(read @ 1..) = page.read(&mut part).await {
        let Ok(allowed) = may_send.acquire_many(read as u32).await else { break };
        allowed.forget();
        if leaving.send((stream, Some(Msg::new(json!({ "op": "data" }), &part[..read])))).await.is_err() {
            return;
        }
    }
    let _ = leaving.send((stream, None)).await;
}

/// Writes what the runner sent to the page's end, telling the runner as it is taken, until the stream ends.
async fn carry_to_page(stream: u32, mut arrived: mpsc::UnboundedReceiver<Vec<u8>>, mut page: WriteHalf<DuplexStream>, may_get: Arc<Mutex<usize>>, leaving: mpsc::Sender<Leaving>) {
    let mut taken = 0;
    while let Some(bytes) = arrived.recv().await {
        if page.write_all(&bytes).await.is_err() {
            let _ = leaving.send((stream, None)).await;
            return;
        }
        taken += bytes.len();
        if taken >= TAKEN_EVERY {
            *may_get.lock().unwrap_or_else(|e| e.into_inner()) += taken;
            let _ = leaving.send((stream, Some(Msg::new(json!({ "op": "taken", "bytes": taken }), [])))).await;
            taken = 0;
        }
    }
    let _ = page.shutdown().await;
}
