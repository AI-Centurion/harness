//! A runner's tunnel from end to end, these tests being the runner, on the relay with no direct link.

use serde_json::{json, Value};
use snow::{Builder, StatelessTransportState};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use tokio::sync::oneshot;

use super::automerge::StopAutomerge;
use super::carry::Carry;
use super::item::{BoxRequest, BriefBoxes};
use super::servers::Ask;
use super::tests::{append, on_run};
use super::wire::{CONTROL, FILES};
use super::*;
use crate::db::RunnerServer;
use crate::remote::tunnel::PARAMS;

const DEVICE: DeviceId = [1; 8];
const SOON: Duration = Duration::from_secs(5);

/// Both ends of a handshake as a runner makes it: the runner's and this Mac's.
fn ciphers() -> (StatelessTransportState, Cipher) {
    let pair = || Builder::new(PARAMS.parse().unwrap()).generate_keypair().unwrap();
    let (mac, runner) = (pair(), pair());
    let mut init = Builder::new(PARAMS.parse().unwrap()).local_private_key(&runner.private).unwrap().remote_public_key(&mac.public).unwrap().build_initiator().unwrap();
    let mut buffer = vec![0; 1024];
    let n = init.write_message(b"{}", &mut buffer).unwrap();
    let (second, cipher) = Responder::read(&mac.private, &buffer[..n]).unwrap().0.answer(b"{}").unwrap();
    init.read_message(&second, &mut buffer).unwrap();
    (init.into_stateless_transport_mode().unwrap(), cipher)
}

/// The runner's end of a tunnel this Mac carries, and what the app asks of it.
struct Runner {
    state: StatelessTransportState,
    sent: u64,
    to_mac: mpsc::UnboundedSender<Vec<u8>>,
    from_mac: mpsc::Receiver<Out>,
    assembler: Assembler,
    asks: mpsc::Sender<Ask>,
    tokens: mpsc::Sender<String>,
    lists: mpsc::UnboundedReceiver<Vec<String>>,
    carrying: tokio::task::JoinHandle<()>,
}

impl Runner {
    fn connect(files: RunFiles) -> Self {
        let (state, cipher) = ciphers();
        let (to_mac, inbound) = mpsc::unbounded_channel();
        let (link, from_mac) = mpsc::channel(64);
        let (leave, leaving) = mpsc::channel(64);
        let (asks, asked) = mpsc::channel(64);
        let (tokens, new_tokens) = mpsc::channel(1);
        let (save, lists) = mpsc::unbounded_channel();
        let save_list = Box::new(move |listed: &[RunnerServer]| save.send(listed.iter().map(|s| s.name.clone()).collect()).map_err(|e| e.to_string()));
        let stop_automerge: StopAutomerge = Arc::new(|reason: &str| Ok(format!("Stopped: {reason}")));
        // As the Mac does for a run whose item is 12.
        let brief_boxes: BriefBoxes = Arc::new(|request: &BoxRequest| match request {
            BoxRequest::Tick { number, .. } | BoxRequest::OpenBoxes { number } if harness_core::cli::item_number(number) != Ok(12) => Err(format!("Item {number} is not the item you work on.")),
            BoxRequest::Tick { .. } => Ok(String::new()),
            BoxRequest::OpenBoxes { .. } => Ok("First box".into()),
        });
        let carry = Carry::new(inbound, files, Wire::new(DEVICE, link, cipher), leave, save_list, stop_automerge, brief_boxes);
        let carrying = tokio::spawn(carry.run(Held::default(), new_tokens, asked, leaving));
        Runner { state, sent: 0, to_mac, from_mac, assembler: Assembler::default(), asks, tokens, lists, carrying }
    }

    fn send(&mut self, stream: u32, msg: &Msg, end: bool) {
        for plain in frames(stream, msg, end) {
            let mut frame = vec![0; 8 + plain.len() + 16];
            frame[..8].copy_from_slice(&self.sent.to_be_bytes());
            self.state.write_message(self.sent, &plain, &mut frame[8..]).unwrap();
            self.sent += 1;
            self.to_mac.send(frame).unwrap();
        }
    }

    fn say(&mut self, header: Value) {
        self.send(CONTROL, &Msg::new(header, []), false);
    }

    /// The next message this Mac sent, with its stream, but for the task's inbox, which comes at any time.
    async fn next(&mut self) -> (u32, Msg) {
        loop {
            let Some(Out::Frame(DEVICE, frame)) = tokio::time::timeout(SOON, self.from_mac.recv()).await.unwrap() else { panic!("the tunnel closed") };
            let mut plain = vec![0; frame.len()];
            let n = self.state.read_message(u64::from_be_bytes(frame[..8].try_into().unwrap()), &frame[8..], &mut plain).unwrap();
            match self.assembler.take(&plain[..n]).unwrap() {
                Arrived::Message { stream, msg, .. } if msg.header["op"] != "append" => return (stream, msg),
                _ => {}
            }
        }
    }

    async fn list_web_at_5173(&mut self) {
        let server = |name: &str, port: u16, running: bool| json!({ "name": name, "address": format!("http://localhost:{port}"), "path": "/", "running": running });
        self.say(json!({ "op": "servers", "servers": [server("web", 5173, true), server("ended", 5174, false)] }));
        assert_eq!(tokio::time::timeout(SOON, self.lists.recv()).await.unwrap().unwrap(), ["web", "ended"]);
    }

    async fn ask(&self, port: u16) -> Result<DuplexStream, String> {
        let (reply, answer) = oneshot::channel();
        assert!(self.asks.send(Ask::Connect { port, reply }).await.is_ok());
        answer.await.unwrap()
    }

    /// Whether this Mac closes the tunnel, as it does on anything a runner may not send.
    async fn closes(self) -> bool {
        tokio::time::timeout(SOON, self.carrying).await.is_ok()
    }
}

#[test]
fn a_page_reaches_a_listed_server_and_no_other_port() {
    tauri::async_runtime::block_on(async {
        let mut runner = Runner::connect(on_run("carry-connect", "run-connect").0);
        assert_eq!(runner.next().await.1.header["op"], "launch");
        assert!(runner.ask(5173).await.is_err());
        runner.list_web_at_5173().await;
        for port in [22, 5174] {
            assert_eq!(runner.ask(port).await.unwrap_err(), "The GitHub runner lists no server at that port.");
        }

        let mut page = runner.ask(5173).await.unwrap();
        let (stream, msg) = runner.next().await;
        assert_eq!(msg.header, json!({ "op": "connect", "port": 5173 }));
        page.write_all(b"GET /").await.unwrap();
        assert_eq!(runner.next().await, (stream, Msg::new(json!({ "op": "data" }), "GET /")));
        runner.send(stream, &Msg::new(json!({ "op": "data" }), "hello"), true);
        let mut answer = String::new();
        page.read_to_string(&mut answer).await.unwrap();
        assert_eq!(answer, "hello");
    });
}

#[test]
fn a_runner_that_opens_a_connection_or_asks_for_anything_else_is_dropped() {
    tauri::async_runtime::block_on(async {
        let refused = [
            (2, json!({ "op": "connect", "port": 1420 })),
            (2, json!({ "op": "data" })),
            (CONTROL, json!({ "op": "call", "cmd": "list_projects" })),
            (CONTROL, json!({ "op": "servers", "servers": [{ "name": "web", "address": "http://192.168.1.1:80", "path": "/", "running": true }] })),
            (FILES, json!({ "op": "call", "cmd": "list_projects" })),
        ];
        for (i, (stream, header)) in refused.into_iter().enumerate() {
            let name = format!("carry-refused-{i}");
            let mut runner = Runner::connect(on_run(&name, &name).0);
            runner.send(stream, &Msg::new(header.clone(), []), false);
            assert!(runner.closes().await, "{header}");
        }
    });
}

#[test]
fn the_tunnel_carries_the_tasks_files_new_tokens_and_a_server_to_stop() {
    tauri::async_runtime::block_on(async {
        let (files, folder) = on_run("carry-files", "run-files");
        let mut runner = Runner::connect(files);
        assert_eq!(runner.next().await.0, FILES);
        runner.tokens.send("token".into()).await.unwrap();
        assert_eq!(runner.next().await, (FILES, Msg::new(json!({ "op": "token" }), "token")));
        assert!(runner.asks.send(Ask::Stop { port: 5173 }).await.is_ok());
        assert_eq!(runner.next().await, (CONTROL, Msg::new(json!({ "op": "stop server", "port": 5173 }), [])));

        runner.send(FILES, &append("transcript", 0, "one\n"), false);
        runner.say(json!({ "op": "received", "upTo": 1 }));
        runner.say(json!({ "op": "direct lost" }));
        runner.list_web_at_5173().await;
        assert_eq!(std::fs::read_to_string(folder.join("session.jsonl")).unwrap(), "one\n");
    });
}

#[test]
fn a_request_to_stop_automerge_is_answered_and_one_naming_an_item_closes_the_tunnel() {
    tauri::async_runtime::block_on(async {
        let mut runner = Runner::connect(on_run("carry-automerge", "run-carry-automerge").0);
        assert_eq!(runner.next().await.1.header["op"], "launch");
        runner.say(json!({ "op": "automerge stop", "id": "a1", "reason": "Which colour?" }));
        let said = json!({ "op": "automerge stopped", "id": "a1", "said": "Stopped: Which colour?" });
        assert_eq!(runner.next().await, (CONTROL, Msg::new(said, [])));
        runner.say(json!({ "op": "automerge stop", "id": "a2", "item": 7 }));
        assert!(runner.closes().await);
    });
}

#[test]
fn requests_to_list_and_tick_boxes_are_answered_a_refusal_too_and_one_without_a_box_closes_the_tunnel() {
    tauri::async_runtime::block_on(async {
        let mut runner = Runner::connect(on_run("carry-item", "run-carry-item").0);
        assert_eq!(runner.next().await.1.header["op"], "launch");
        runner.say(json!({ "op": "item open-boxes", "id": "b1", "item": "T12" }));
        assert_eq!(runner.next().await, (CONTROL, Msg::new(json!({ "op": "item answered", "id": "b1", "said": "First box" }), [])));
        runner.say(json!({ "op": "item tick", "id": "b2", "item": "12", "box": "First box" }));
        assert_eq!(runner.next().await, (CONTROL, Msg::new(json!({ "op": "item answered", "id": "b2", "said": "" }), [])));
        runner.say(json!({ "op": "item tick", "id": "b3", "item": "13", "box": "First box" }));
        let refused = json!({ "op": "item answered", "id": "b3", "failed": "Item 13 is not the item you work on." });
        assert_eq!(runner.next().await, (CONTROL, Msg::new(refused, [])));
        runner.say(json!({ "op": "item tick", "id": "b4", "item": "12" }));
        assert!(runner.closes().await);
    });
}

#[test]
fn a_runner_whose_run_ended_is_told_to_stop() {
    tauri::async_runtime::block_on(async {
        let mut runner = Runner::connect(on_run("carry-ended", "run-carry-ended").0);
        assert_eq!(runner.next().await.1.header["op"], "launch");
        crate::agent::end_remote_run("json:carry-ended");
        assert_eq!(runner.next().await.1.header["op"], "stop");
        assert!(runner.closes().await);
    });
}
