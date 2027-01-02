//! A stand-in for LinkedIn's site: a local HTTP server that answers the helper's requests from made-up data, and
//! records them.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use super::made_up::MadeUpInbox;

/// One request as the helper sent it.
#[derive(Clone, Debug)]
pub struct Recorded {
    pub method: String,
    pub target: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Recorded {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// What the stand-in answers: `inbox`, unless the session is one it does not know.
pub struct StandIn {
    pub address: String,
    pub inbox: Mutex<MadeUpInbox>,
    pub requests: Mutex<Vec<Recorded>>,
    /// The li_at it accepts; any other is sent to the sign-in page.
    pub session: Mutex<String>,
    /// Sends every request to a security check instead.
    pub security_check: Mutex<bool>,
}

pub struct Answer {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl Answer {
    pub fn json(body: serde_json::Value) -> Answer {
        Answer {
            status: 200,
            headers: vec![("Content-Type", "application/json".into())],
            body: body.to_string().into_bytes(),
        }
    }

    pub fn redirect(to: &str) -> Answer {
        Answer {
            status: 302,
            headers: vec![("Location", to.into())],
            body: vec![],
        }
    }
}

impl StandIn {
    /// Starts the server, on a port of its own, with the made-up inbox.
    pub fn start() -> Arc<StandIn> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let inbox = Mutex::new(MadeUpInbox::new(&address));
        let stand_in = Arc::new(StandIn {
            address,
            inbox,
            requests: Mutex::default(),
            session: Mutex::new("good".into()),
            security_check: Mutex::new(false),
        });
        let serving = stand_in.clone();
        std::thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                let serving = serving.clone();
                std::thread::spawn(move || serving.serve(connection));
            }
        });
        stand_in
    }

    pub fn requests_to(&self, part: &str) -> Vec<Recorded> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.target.contains(part))
            .cloned()
            .collect()
    }

    fn serve(&self, connection: TcpStream) {
        let Some(request) = read_request(&connection) else {
            return;
        };
        self.requests.lock().unwrap().push(request.clone());
        let answer = self.answer(&request);
        let mut out = &connection;
        let mut head = format!(
            "HTTP/1.1 {} Stand-in\r\nContent-Length: {}\r\nConnection: close\r\n",
            answer.status,
            answer.body.len()
        );
        for (name, value) in answer.headers {
            head += &format!("{name}: {value}\r\n");
        }
        let _ = out
            .write_all(format!("{head}\r\n").as_bytes())
            .and_then(|_| out.write_all(&answer.body));
    }

    fn answer(&self, request: &Recorded) -> Answer {
        if *self.security_check.lock().unwrap() {
            return Answer::redirect("https://www.linkedin.com/checkpoint/challenge/made-up");
        }
        let session = format!("li_at={}", self.session.lock().unwrap());
        let signed_in = request
            .header("cookie")
            .is_some_and(|c| c.split("; ").any(|pair| pair == session));
        if request.target.starts_with("/files/") {
            return self.inbox.lock().unwrap().file(&request.target);
        }
        if !signed_in {
            return Answer::redirect("https://www.linkedin.com/uas/login?session_redirect=x");
        }
        self.inbox
            .lock()
            .unwrap()
            .answer(&request.method, &request.target, &request.body)
    }
}

fn read_request(connection: &TcpStream) -> Option<Recorded> {
    let mut reader = BufReader::new(connection);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next()?.to_string(), parts.next()?.to_string());
    let mut headers = Vec::new();
    loop {
        line.clear();
        reader.read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim_end().split_once(": ") else {
            break;
        };
        headers.push((name.to_string(), value.to_string()));
    }
    let length = headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some(Recorded {
        method,
        target,
        headers,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}
