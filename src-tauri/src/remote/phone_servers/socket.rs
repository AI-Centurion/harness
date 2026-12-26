//! One WebSocket of a server's page: this Mac opens it to the server and passes its messages both ways. The page's first
//! message has `{path, protocols, cookie}`; this Mac answers `{open, protocol}` or `{error}`. Then each message is one of
//! the WebSocket's, `{text: true}` for text, and `{close, reason}` ends it.

use axum::http::{header, HeaderValue};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::handshake::client::Request;
use tokio_tungstenite::tungstenite::protocol::{frame::coding::CloseCode, CloseFrame};
use tokio_tungstenite::tungstenite::Message;

use super::page_stream::PageStream;
use super::*;

/// The close code of a WebSocket that closed with none.
const NO_CODE: u16 = 1005;

pub(super) async fn carry(app: AppHandle, address: Address, stream: u32, msg: Msg, mut inputs: mpsc::UnboundedReceiver<Msg>, replies: mpsc::UnboundedSender<Reply>) {
    let page = PageStream::new(stream, replies);
    let opened = async {
        let request = to_request(&msg.header, &address)?;
        tokio_tungstenite::client_async(request, address.connect(&app).await?).await.map_err(|e| e.to_string())
    };
    let (socket, answer) = match opened.await {
        Ok(opened) => opened,
        Err(e) => return page.fail(&e),
    };
    let protocol = answer.headers().get(header::SEC_WEBSOCKET_PROTOCOL).and_then(|p| p.to_str().ok()).unwrap_or_default();
    page.say(json!({ "open": true, "protocol": protocol }));
    let (mut to_server, mut from_server) = socket.split();
    let to_page = async {
        while let Some(Ok(message)) = from_server.next().await {
            match message {
                Message::Text(text) => page.send(json!({ "text": true }), text.as_bytes()).await,
                Message::Binary(bytes) => page.send(json!({}), &bytes).await,
                Message::Close(frame) => {
                    let (code, reason) = frame.map_or((NO_CODE, String::new()), |f| (f.code.into(), f.reason.to_string()));
                    return page.end(json!({ "close": code, "reason": reason }));
                }
                _ => {}
            }
        }
        page.fail("The connection to the server was lost.");
    };
    let from_page = async {
        while let Some(msg) = inputs.recv().await {
            if let Some(bytes) = msg.header["taken"].as_u64() {
                page.taken(bytes);
            } else if to_server.send(to_message(msg)).await.is_err() {
                break;
            }
        }
        // The page has gone; the server is told if it was not.
        let _ = to_server.close().await;
    };
    tokio::select! {
        () = to_page => {}
        () = from_page => {}
    }
}

/// The handshake as the server's own page would send it.
pub(super) fn to_request(asked: &Value, address: &Address) -> Result<Request, String> {
    let path = asked["path"].as_str().filter(|p| p.starts_with('/')).ok_or("The path must start with a slash.")?;
    let mut request = format!("ws://{}{path}", address.authority()).into_client_request().map_err(|e| e.to_string())?;
    let mut set = |name, value: &str| {
        if let (false, Ok(value)) = (value.is_empty(), HeaderValue::from_str(value)) {
            request.headers_mut().insert(name, value);
        }
    };
    set(header::ORIGIN, &address.origin());
    set(header::COOKIE, asked["cookie"].as_str().unwrap_or_default());
    set(header::SEC_WEBSOCKET_PROTOCOL, asked["protocols"].as_str().unwrap_or_default());
    Ok(request)
}

fn to_message(msg: Msg) -> Message {
    if let Some(code) = msg.header["close"].as_u64() {
        let code = CloseCode::from(u16::try_from(code).unwrap_or(1000));
        let reason = msg.header["reason"].as_str().unwrap_or_default().to_string();
        return Message::Close(code.is_allowed().then(|| CloseFrame { code, reason: reason.into() }));
    }
    match String::from_utf8(msg.body) {
        Ok(text) if msg.header["text"] == true => Message::text(text),
        Ok(text) => Message::binary(text.into_bytes()),
        Err(e) => Message::binary(e.into_bytes()),
    }
}
