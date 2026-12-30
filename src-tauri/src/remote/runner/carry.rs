//! What goes over a runner's tunnel once it is let in: its task's files, the list of its servers, the connections
//! this Mac opens to those, and its worker's requests to stop its item's automerge and to list and tick its brief's
//! boxes.

use serde_json::json;

use super::automerge::{self, StopAutomerge};
use super::connections::{Connections, Leaving};
use super::files::{Held, RunFiles};
use super::item::{self, BriefBoxes};
use super::servers::{self, Ask};
use super::wire::{DirectEvent, Wire, CONTROL, FILES};
use super::*;
use crate::db::RunnerServer;

/// How often the inbox is looked at for new messages, and the run for having ended.
const LOOK: Duration = Duration::from_millis(300);

/// Keeps a runner's list of servers, for the app to show.
pub(super) type SaveList = Box<dyn Fn(&[RunnerServer]) -> Result<(), String> + Send>;

pub(super) struct Carry {
    inbound: mpsc::UnboundedReceiver<Vec<u8>>,
    files: RunFiles,
    wire: Wire,
    connections: Connections,
    /// The servers the runner lists, by port: the only ones it is asked for a connection to.
    ports: Vec<u16>,
    save_list: SaveList,
    stop_automerge: StopAutomerge,
    brief_boxes: BriefBoxes,
    /// The answers to the runner's requests to stop automerge and about its brief's boxes, as each is done.
    answers: (mpsc::UnboundedSender<Msg>, mpsc::UnboundedReceiver<Msg>),
}

impl Carry {
    pub(super) fn new(inbound: mpsc::UnboundedReceiver<Vec<u8>>, files: RunFiles, wire: Wire, leave: mpsc::Sender<Leaving>, save_list: SaveList, stop_automerge: StopAutomerge, brief_boxes: BriefBoxes) -> Self {
        let answers = mpsc::unbounded_channel();
        Carry { inbound, files, wire, connections: Connections::new(leave), ports: Vec::new(), save_list, stop_automerge, brief_boxes, answers }
    }

    /// Carries the files and the servers' connections until the tunnel drops, the runner sends something else, or its
    /// run ends.
    pub(super) async fn run(mut self, mut has: Held, mut tokens: mpsc::Receiver<String>, mut asked: mpsc::Receiver<Ask>, mut leaving: mpsc::Receiver<Leaving>) {
        let mut look = tokio::time::interval(LOOK);
        if !self.wire.send(FILES, &Msg::new(json!({ "op": "launch" }), self.files.launch()), false).await {
            return;
        }
        loop {
            let open = tokio::select! {
                frame = self.inbound.recv() => match frame {
                    Some(frame) => self.arrived(frame, false).await,
                    None => false,
                },
                event = self.wire.direct_event() => match event {
                    DirectEvent::Frame(frame) => self.arrived(frame, true).await,
                    DirectEvent::Lost => self.wire.lose_direct(true).await,
                    DirectEvent::Answered(sdp) => self.wire.send_answer(&sdp).await,
                },
                _ = look.tick() => self.look(&mut has).await && self.wire.confirm().await,
                Some(token) = tokens.recv() => self.wire.send(FILES, &Msg::new(json!({ "op": "token" }), token.into_bytes()), false).await,
                Some(ask) = asked.recv() => self.act(ask).await,
                Some((stream, msg)) = leaving.recv() => self.leave(stream, msg).await,
                Some(answer) = self.answers.1.recv() => self.wire.send(CONTROL, &answer, false).await,
            };
            if !open {
                return;
            }
        }
    }

    async fn arrived(&mut self, frame: Vec<u8>, over_direct: bool) -> bool {
        let Some(messages) = self.wire.open(frame, over_direct) else { return false };
        for arrived in messages {
            let taken = match arrived {
                Arrived::Part => true,
                Arrived::Message { stream: CONTROL, msg, .. } => self.controlled(&msg).await,
                Arrived::Message { stream: FILES, msg, .. } => self.files.take(&msg).is_ok(),
                Arrived::Message { stream, msg, end } => self.connections.arrived(stream, Some(msg), end).is_ok(),
                Arrived::End(stream) => stream > FILES && self.connections.arrived(stream, None, true).is_ok(),
            };
            if !taken {
                return false;
            }
        }
        !self.wire.confirms_soon() || self.wire.confirm().await
    }

    /// Acts on one of the tunnel's own messages: all a runner can say but for its files and the servers' answers.
    async fn controlled(&mut self, msg: &Msg) -> bool {
        match msg.header["op"].as_str().unwrap_or_default() {
            "servers" => self.listed(msg),
            "automerge stop" => self.stop_automerge(msg),
            "item tick" | "item open-boxes" => self.brief_boxes(msg),
            "rtc" => self.wire.answer(msg.header["sdp"].as_str().unwrap_or_default()).await,
            "received" => {
                self.wire.confirmed(msg.header["upTo"].as_u64().unwrap_or_default());
                true
            }
            "direct lost" => self.wire.lose_direct(false).await,
            _ => false,
        }
    }

    fn listed(&mut self, msg: &Msg) -> bool {
        let Ok(listed) = servers::read_list(&msg.header) else { return false };
        self.ports = listed.iter().filter(|s| s.running).filter_map(|s| servers::port_of(&s.address)).collect();
        if let Err(e) = (self.save_list)(&listed) {
            eprintln!("remote: could not list a runner's servers: {e}");
        }
        true
    }

    /// Stops the automerge of the run's item, away from the tunnel, as GitHub may take a while; the answer goes back
    /// once it is done.
    fn stop_automerge(&self, msg: &Msg) -> bool {
        let Some((id, reason)) = automerge::read_request(&msg.header) else { return false };
        let (stop, answers) = (self.stop_automerge.clone(), self.answers.0.clone());
        tokio::task::spawn_blocking(move || answers.send(automerge::answer(&id, stop(&reason))));
        true
    }

    /// Lists or ticks the boxes of the run's item's brief, away from the tunnel, as it waits for the app's database;
    /// the answer goes back once it is done.
    fn brief_boxes(&self, msg: &Msg) -> bool {
        let Some((id, request)) = item::read_request(&msg.header) else { return false };
        let (boxes, answers) = (self.brief_boxes.clone(), self.answers.0.clone());
        tokio::task::spawn_blocking(move || answers.send(item::answer(&id, boxes(&request))));
        true
    }

    async fn act(&mut self, ask: Ask) -> bool {
        match ask {
            Ask::Stop { port } => self.wire.send(CONTROL, &servers::stop_message(port), false).await,
            Ask::Connect { port, reply } if !self.ports.contains(&port) => {
                let _ = reply.send(Err("The GitHub runner lists no server at that port.".into()));
                true
            }
            Ask::Connect { port, reply } => {
                let (stream, page) = self.connections.open();
                let _ = reply.send(Ok(page));
                self.wire.send(stream, &Msg::new(json!({ "op": "connect", "port": port }), []), false).await
            }
        }
    }

    /// Sends what a connection's tasks have for the runner, unless its stream ended meanwhile.
    async fn leave(&mut self, stream: u32, msg: Option<Msg>) -> bool {
        if !self.connections.sends(stream, msg.is_none()) {
            return true;
        }
        match msg {
            Some(msg) => self.wire.send(stream, &msg, false).await,
            None => self.wire.end(stream).await,
        }
    }

    /// Sends what the runner does not have yet; tells it to stop once its run has ended.
    async fn look(&mut self, has: &mut Held) -> bool {
        if self.files.ended() {
            self.wire.send(FILES, &Msg::new(json!({ "op": "stop" }), []), false).await;
            return false;
        }
        while let Some(msg) = self.files.unsent(has) {
            if !self.wire.send(FILES, &msg, false).await {
                return false;
            }
        }
        true
    }
}
