//! One request of a server's page. The page's first message has `{method, path, headers, body}`, `body` telling whether
//! messages with the request's body follow, the last with `last`. This Mac answers `{status, headers}`, then messages
//! with the body. Each side tells the other `{taken}`, the bytes it has passed on. The page ends the stream to cancel.

use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{header, HeaderName, HeaderValue, Method};
use axum::response::Response;
use futures_util::StreamExt;
use serde_json::{json, Value};

use super::page_stream::PageStream;
use super::*;

/// How many messages of a request's body wait for the server: more than the page sends ahead (relay/server-pages/requests.js).
const WAITING: usize = 64;

pub(super) async fn carry(app: AppHandle, address: Address, stream: u32, msg: Msg, mut inputs: mpsc::UnboundedReceiver<Msg>, replies: mpsc::UnboundedSender<Reply>) {
    let page = PageStream::new(stream, replies);
    let (send_body, arriving) = mpsc::channel(WAITING);
    let body = if msg.header["body"] == true { Body::from_stream(uploaded(arriving, page.clone())) } else { Body::empty() };
    let answering = async {
        match ask(&app, &address, &msg.header, body).await {
            Ok(answer) => pass_on(answer, &page).await,
            Err(e) => page.fail(&format!("The server did not answer: {e}")),
        }
    };
    tokio::select! {
        () = answering => {}
        () = take_inputs(&mut inputs, &page, send_body) => {}
    }
}

/// Acts on what the page sends until it ends the stream.
async fn take_inputs(inputs: &mut mpsc::UnboundedReceiver<Msg>, page: &PageStream, send_body: mpsc::Sender<Bytes>) {
    let mut send_body = Some(send_body);
    while let Some(msg) = inputs.recv().await {
        if let Some(bytes) = msg.header["taken"].as_u64() {
            page.taken(bytes);
            continue;
        }
        let sent = msg.body.is_empty() || send_body.as_ref().is_some_and(|s| s.try_send(msg.body.into()).is_ok());
        if !sent {
            return page.fail("The page sent more than it may.");
        }
        if msg.header["last"] == true {
            send_body = None;
        }
    }
}

/// A request's body as it arrives, telling the page as each part goes to the server.
fn uploaded(arriving: mpsc::Receiver<Bytes>, page: PageStream) -> impl futures_util::Stream<Item = Result<Bytes, std::io::Error>> {
    futures_util::stream::unfold((arriving, page), |(mut arriving, page)| async move {
        let bytes = arriving.recv().await?;
        page.say(json!({ "taken": bytes.len() }));
        Some((Ok(bytes), (arriving, page)))
    })
}

async fn ask(app: &AppHandle, address: &Address, asked: &Value, body: Body) -> Result<Response, String> {
    let page_origin = own_relay::server_pages_origin(app).unwrap_or_default();
    let request = to_request(asked, &page_origin, body)?;
    crate::server_pages::exchange(address.connect(app).await?, address, &page_origin, request).await
}

/// The request the page asked for. A service worker is not shown a request's `Origin`, so this adds the page's own where
/// a browser sends one.
pub(super) fn to_request(asked: &Value, page_origin: &str, body: Body) -> Result<Request, String> {
    let text = |name: &str| asked[name].as_str().unwrap_or_default();
    let method = Method::from_bytes(text("method").as_bytes()).map_err(|e| e.to_string())?;
    let path = text("path");
    if !path.starts_with('/') {
        return Err("The path must start with a slash.".into());
    }
    let mut request = Request::builder().method(&method).uri(path).body(body).map_err(|e| e.to_string())?;
    for pair in asked["headers"].as_array().into_iter().flatten() {
        let (name, value) = (pair[0].as_str().unwrap_or_default(), pair[1].as_str().unwrap_or_default());
        if let (Ok(name), Ok(value)) = (HeaderName::try_from(name), HeaderValue::from_str(value)) {
            request.headers_mut().append(name, value);
        }
    }
    if method != Method::GET && method != Method::HEAD {
        request.headers_mut().insert(header::ORIGIN, HeaderValue::from_str(page_origin).map_err(|e| e.to_string())?);
    }
    // The page gets the body as it comes and cannot unpack it.
    request.headers_mut().insert(header::ACCEPT_ENCODING, HeaderValue::from_static("identity"));
    Ok(request)
}

async fn pass_on(answer: Response, page: &PageStream) {
    let headers: Vec<_> = answer.headers().iter().map(|(name, value)| json!([name.as_str(), String::from_utf8_lossy(value.as_bytes())])).collect();
    page.say(json!({ "status": answer.status().as_u16(), "headers": headers }));
    let mut body = answer.into_body().into_data_stream();
    while let Some(part) = body.next().await {
        match part {
            Ok(bytes) => page.send_parts(&bytes).await,
            Err(e) => return page.fail(&e.to_string()),
        }
    }
    page.end(json!({}));
}
