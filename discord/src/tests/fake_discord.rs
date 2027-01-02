//! A stand-in for Discord on this machine, with made-up data: a REST API that answers from a table the test fills and
//! records what it was asked, and a gateway whose connections the test drives.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use tungstenite::protocol::frame::coding::CloseCode;
use tungstenite::protocol::CloseFrame;
use tungstenite::Message;

use crate::rest::Endpoints;

/// A request the REST API was asked.
#[derive(Clone, Debug)]
pub struct Asked {
    pub method: String,
    /// The path after the API's version, with its query.
    pub path: String,
    pub authorization: String,
    pub body: Value,
}

/// What the gateway's test does with one connection.
pub enum Control {
    Send(Value),
    Close(u16),
}

/// One connection to the gateway: what it opened with (identify or resume), and how to drive it.
pub struct GatewayConnection {
    pub opening: Value,
    control: Sender<Control>,
    sequence: u64,
}

impl GatewayConnection {
    pub fn dispatch(&mut self, name: &str, data: Value) {
        self.sequence += 1;
        let _ = self.control.send(Control::Send(json!({ "op": 0, "t": name, "s": self.sequence, "d": data })));
    }

    pub fn send(&self, payload: Value) {
        let _ = self.control.send(Control::Send(payload));
    }

    pub fn close(&self, code: u16) {
        let _ = self.control.send(Control::Close(code));
    }
}

type Answers = Arc<Mutex<HashMap<String, (u16, Value)>>>;

pub struct FakeDiscord {
    pub endpoints: Endpoints,
    answers: Answers,
    asked: Arc<Mutex<Vec<Asked>>>,
    connections: Receiver<GatewayConnection>,
}

impl FakeDiscord {
    pub fn start() -> FakeDiscord {
        let api = TcpListener::bind("127.0.0.1:0").unwrap();
        let gateway = TcpListener::bind("127.0.0.1:0").unwrap();
        let api_address = format!("http://{}", api.local_addr().unwrap());
        let endpoints = Endpoints {
            api: format!("{api_address}/api/v9"),
            gateway: format!("ws://{}/?v=9&encoding=json", gateway.local_addr().unwrap()),
            file_servers: vec![format!("{api_address}/files/")],
        };
        let answers: Answers = Arc::default();
        let asked: Arc<Mutex<Vec<Asked>>> = Arc::default();
        let (record, connections) = channel();
        let (table, log) = (answers.clone(), asked.clone());
        std::thread::spawn(move || {
            for stream in api.incoming().flatten() {
                let (table, log) = (table.clone(), log.clone());
                std::thread::spawn(move || answer_http(stream, &table, &log));
            }
        });
        std::thread::spawn(move || {
            for stream in gateway.incoming().flatten() {
                let record = record.clone();
                std::thread::spawn(move || run_gateway_connection(stream, record));
            }
        });
        FakeDiscord { endpoints, answers, asked, connections }
    }

    /// Answers `method path` (the path after the API's version, with its query) with `status` and `body`.
    pub fn answer(&self, method: &str, path: &str, status: u16, body: Value) {
        self.answers.lock().unwrap().insert(format!("{method} {path}"), (status, body));
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }

    /// Whether a request whose `method path` starts with `start` was asked.
    pub fn was_asked(&self, start: &str) -> bool {
        self.asked().iter().any(|a| format!("{} {}", a.method, a.path).starts_with(start))
    }

    /// The next connection to the gateway, once it has identified or resumed.
    pub fn next_connection(&self) -> GatewayConnection {
        self.connections.recv_timeout(Duration::from_secs(10)).expect("the helper did not connect to the gateway")
    }

    /// Whether another connection comes within `wait`.
    pub fn connects_within(&self, wait: Duration) -> bool {
        self.connections.recv_timeout(wait).is_ok()
    }
}

fn answer_http(stream: TcpStream, table: &Answers, log: &Mutex<Vec<Asked>>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let mut parts = line.split_whitespace();
    let (method, full_path) = (parts.next().unwrap_or_default().to_string(), parts.next().unwrap_or_default().to_string());
    let mut headers = HashMap::new();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).is_err() || header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    let length: usize = headers.get("content-length").and_then(|l| l.parse().ok()).unwrap_or(0);
    let mut body = vec![0; length];
    let _ = reader.read_exact(&mut body);
    let (status, bytes) = if let Some(file) = full_path.strip_prefix("/files/") {
        (200, format!("made-up file {file}").into_bytes())
    } else {
        let path = full_path.strip_prefix("/api/v9").unwrap_or(&full_path).to_string();
        log.lock().unwrap().push(Asked {
            method: method.clone(),
            path: path.clone(),
            authorization: headers.get("authorization").cloned().unwrap_or_default(),
            body: serde_json::from_slice(&body).unwrap_or(Value::Null),
        });
        let (status, answer) = table.lock().unwrap().get(&format!("{method} {path}")).cloned().unwrap_or((404, json!({ "message": "Unknown" })));
        (status, answer.to_string().into_bytes())
    };
    let mut stream = stream;
    let head = format!("HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", bytes.len());
    let _ = stream.write_all(head.as_bytes()).and_then(|_| stream.write_all(&bytes)).and_then(|_| stream.flush());
}

/// Says hello with a short heartbeat interval, waits for identify or resume, then answers heartbeats and carries out
/// the test's controls until the connection ends.
fn run_gateway_connection(stream: TcpStream, record: Sender<GatewayConnection>) {
    let timeouts = stream.try_clone().unwrap();
    let Ok(mut socket) = tungstenite::accept(stream) else { return };
    timeouts.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
    let _ = socket.send(Message::text(json!({ "op": 10, "d": { "heartbeat_interval": 300 } }).to_string()));
    let (control, controls) = channel();
    let mut recorded = false;
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => {
                let payload: Value = serde_json::from_str(text.as_str()).unwrap_or(Value::Null);
                match payload["op"].as_i64() {
                    Some(1) => drop(socket.send(Message::text(json!({ "op": 11 }).to_string()))),
                    Some(2 | 6) if !recorded => {
                        recorded = true;
                        let _ = record.send(GatewayConnection { opening: payload, control: control.clone(), sequence: 0 });
                    }
                    _ => {}
                }
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
        while let Ok(next) = controls.try_recv() {
            match next {
                Control::Send(payload) => drop(socket.send(Message::text(payload.to_string()))),
                Control::Close(code) => {
                    let _ = socket.close(Some(CloseFrame { code: CloseCode::from(code), reason: "".into() }));
                    let _ = socket.flush();
                    std::thread::sleep(Duration::from_millis(100));
                    return;
                }
            }
        }
    }
}
