//! A stand-in for Google's servers and the phone behind them, answering the helper's HTTP requests from made-up data.

pub mod phone;
pub mod records;

use std::collections::HashMap;
use std::io::{PipeWriter, Write};
use std::sync::{Mutex, MutexGuard};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::crypto::payload;
use crate::transport::addresses::{
    ACCOUNT_CONFIGURATION, ACKNOWLEDGE, RECEIVE_MESSAGES, REFRESH_TOKEN, SEND_MESSAGE, SIGN_IN,
    UPLOAD,
};
use crate::transport::http::HttpStream;
use crate::transport::{Http, HttpRequest, HttpResponse};
use crate::wire::{Fields, JsonFields, Message};
use phone::{Phone, Reply};

pub const ACCOUNT_EMAIL: &str = "made-up@example.invalid";
pub const PHONE_REGISTRATION: &str = "phone-registration-1";
const UPLOAD_TARGET: &str = "https://stand-in.invalid/upload-target";
const TOKEN_LIFETIME_MICROS: i64 = 24 * 60 * 60 * 1_000_000;

/// How the stand-in behaves; tests change it as they go.
pub struct Settings {
    /// SignInGaia asks for the bot check when no answer comes with it.
    pub bot_check: bool,
    /// SignInGaia asks for the bot check even with an answer.
    pub bot_check_again: bool,
    /// The status of a token refresh: 200 gives a new token.
    pub refresh_status: u16,
    /// The live connection is refused with this status, when set.
    pub stream_status: Option<u16>,
}

/// One request as the helper sent it.
#[derive(Clone)]
pub struct Recorded {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Recorded {
    pub fn header<'a>(&'a self, name: &'a str) -> Option<&'a str> {
        crate::transport::http::header_values(&self.headers, name).next()
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }
}

pub struct StandInGoogle {
    pub settings: Mutex<Settings>,
    pub phone: Mutex<Phone>,
    requests: Mutex<Vec<Recorded>>,
    stream: Mutex<Option<PipeWriter>>,
    streams_opened: Mutex<usize>,
    uploads: Mutex<HashMap<String, Vec<u8>>>,
    next_delivery: Mutex<u64>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn answer(status: u16, body: impl Into<Vec<u8>>) -> HttpResponse {
    HttpResponse {
        status,
        headers: Vec::new(),
        body: body.into(),
    }
}

/// An error answer of the relay (PROTOCOL.md 2.5).
fn relay_error(status: u16, kind: i64, message: &str, relay_code: Option<i64>) -> HttpResponse {
    let details = relay_code.map(|code| json!([["type.googleapis.com/google.internal.communications.instantmessaging.v1.TachyonError", [code]]])).unwrap_or(Value::Null);
    answer(status, json!([kind, message, details]).to_string())
}

impl StandInGoogle {
    pub fn new() -> StandInGoogle {
        StandInGoogle {
            settings: Mutex::new(Settings {
                bot_check: false,
                bot_check_again: false,
                refresh_status: 200,
                stream_status: None,
            }),
            phone: Mutex::new(Phone::new()),
            requests: Mutex::default(),
            stream: Mutex::default(),
            streams_opened: Mutex::new(0),
            uploads: Mutex::default(),
            next_delivery: Mutex::new(0),
        }
    }

    pub fn settings(&self) -> MutexGuard<'_, Settings> {
        lock(&self.settings)
    }

    pub fn phone(&self) -> MutexGuard<'_, Phone> {
        lock(&self.phone)
    }

    /// The requests sent to `url` so far.
    pub fn requests_to(&self, url: &str) -> Vec<Recorded> {
        lock(&self.requests)
            .iter()
            .filter(|r| r.url == url)
            .cloned()
            .collect()
    }

    pub fn all_requests(&self) -> Vec<Recorded> {
        lock(&self.requests).clone()
    }

    pub fn streams_opened(&self) -> usize {
        *lock(&self.streams_opened)
    }

    /// Ends the live connection, as a network failure would.
    pub fn drop_connection(&self) {
        lock(&self.stream).take();
    }

    /// Keeps a file at the relay, as the phone uploads a received one.
    pub fn keep_upload(&self, file_id: &str, encrypted: Vec<u8>) {
        lock(&self.uploads).insert(file_id.into(), encrypted);
    }

    pub fn upload(&self, file_id: &str) -> Option<Vec<u8>> {
        lock(&self.uploads).get(file_id).cloned()
    }

    /// Sends an update from the phone on the live connection.
    pub fn push_update(&self, update: Message) {
        let reply = self.phone().update(update);
        self.deliver(vec![reply]);
    }

    fn deliver(&self, replies: Vec<Reply>) {
        let keys = self.phone().keys.clone();
        for reply in replies {
            let mut data = Message::new(11)
                .text(1, reply.request_id)
                .int(4, reply.action)
                .bytes(5, reply.unencrypted);
            if let (Some(body), Some(keys)) = (reply.encrypted, &keys) {
                data = data.bytes(8, payload::encrypt(keys, &body));
            }
            let id = {
                let mut next = lock(&self.next_delivery);
                *next += 1;
                format!("delivery-{next}")
            };
            let delivery = Message::new(21)
                .text(1, id)
                .int(2, 19)
                .bytes(12, data.to_binary());
            self.write_item(&Message::new(5).message(2, delivery).to_json());
        }
    }

    fn write_item(&self, item: &Value) {
        if let Some(stream) = lock(&self.stream).as_mut() {
            let _ = stream.write_all(format!(",{item}").as_bytes());
        }
    }

    fn configuration(&self) -> HttpResponse {
        let switches = json!([[["E7HgEf", [null, null, "made-up challenge key"]]]]);
        answer(
            200,
            json!([
                "20260902",
                "made-up",
                null,
                switches,
                [
                    null,
                    ACCOUNT_EMAIL,
                    null,
                    "6f0b2c4e-8d1a-4f3b-9c7e-a5d2e1f08b34"
                ]
            ])
            .to_string(),
        )
    }

    fn sign_in(&self, body: &Value) -> HttpResponse {
        let details = JsonFields::new(body).message(2);
        let settings = self.settings();
        if (settings.bot_check && !details.has(39)) || settings.bot_check_again {
            return relay_error(400, 7, "Bot check wanted", Some(49));
        }
        let registration = STANDARD.encode(PHONE_REGISTRATION);
        let phone_details = STANDARD.encode(
            Message::new(4)
                .int(1, 1)
                .int(2, 1_700_000_000_000)
                .to_binary(),
        );
        let device_data = json!([
            [[5, "Browser-Source-ID", "GDitto"]],
            null,
            [[
                registration,
                null,
                1,
                null,
                null,
                null,
                records::START_MICROS,
                phone_details
            ]]
        ]);
        answer(
            200,
            json!([
                null,
                null,
                device_data,
                [STANDARD.encode("token-1"), TOKEN_LIFETIME_MICROS]
            ])
            .to_string(),
        )
    }

    fn refresh(&self) -> HttpResponse {
        match self.settings().refresh_status {
            200 => answer(
                200,
                json!([
                    null,
                    [STANDARD.encode("token-refreshed"), TOKEN_LIFETIME_MICROS]
                ])
                .to_string(),
            ),
            status => relay_error(status, 16, "Unauthenticated", None),
        }
    }

    fn send_message(&self, body: &Value) -> HttpResponse {
        let routing = JsonFields::new(body).message(2);
        let inner = Fields::parse(&routing.bytes(12)).unwrap();
        let replies = self.phone().receive(&inner);
        self.deliver(replies);
        answer(200, "[]")
    }

    fn start_upload(&self) -> HttpResponse {
        HttpResponse {
            status: 200,
            headers: vec![("x-goog-upload-url".into(), UPLOAD_TARGET.into())],
            body: Vec::new(),
        }
    }

    fn finish_upload(&self, body: &[u8]) -> HttpResponse {
        let file_id = format!("uploaded-{}", lock(&self.uploads).len() + 1);
        self.keep_upload(&file_id, body.to_vec());
        answer(
            200,
            STANDARD.encode(
                Message::new(2)
                    .message(1, Message::new(2).text(1, file_id))
                    .to_binary(),
            ),
        )
    }

    fn download(&self, request: &HttpRequest) -> HttpResponse {
        let metadata =
            crate::transport::http::header_values(&request.headers, "x-goog-download-metadata")
                .next()
                .unwrap_or_default();
        let file_id = Fields::parse(&STANDARD.decode(metadata).unwrap())
            .unwrap()
            .message(1)
            .text(1);
        match self.upload(&file_id) {
            Some(bytes) => answer(200, bytes),
            None => relay_error(404, 5, "Requested entity was not found.", None),
        }
    }
}

impl Http for StandInGoogle {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, String> {
        lock(&self.requests).push(Recorded {
            url: request.url.clone(),
            headers: request.headers.clone(),
            body: request.body.clone(),
        });
        let json = || serde_json::from_slice::<Value>(&request.body).unwrap_or(Value::Null);
        Ok(match (request.method, request.url.as_str()) {
            ("GET", ACCOUNT_CONFIGURATION) => self.configuration(),
            ("POST", SIGN_IN) => self.sign_in(&json()),
            ("POST", REFRESH_TOKEN) => self.refresh(),
            ("POST", SEND_MESSAGE) => self.send_message(&json()),
            ("POST", ACKNOWLEDGE) => answer(200, "[]"),
            ("POST", UPLOAD) => self.start_upload(),
            ("POST", UPLOAD_TARGET) => self.finish_upload(&request.body),
            ("GET", UPLOAD) => self.download(&request),
            _ => answer(404, "not a stand-in address"),
        })
    }

    fn open(&self, request: HttpRequest) -> Result<HttpStream, String> {
        assert_eq!(request.url, RECEIVE_MESSAGES);
        lock(&self.requests).push(Recorded {
            url: request.url.clone(),
            headers: request.headers.clone(),
            body: request.body.clone(),
        });
        *lock(&self.streams_opened) += 1;
        let (reader, mut writer) = std::io::pipe().map_err(|e| e.to_string())?;
        if let Some(status) = self.settings().stream_status {
            return Ok(HttpStream {
                status,
                body: Box::new(reader),
            });
        }
        writer
            .write_all(b"[[[null,null,null,null,[]]")
            .map_err(|e| e.to_string())?;
        *lock(&self.stream) = Some(writer);
        Ok(HttpStream {
            status: 200,
            body: Box::new(reader),
        })
    }
}
