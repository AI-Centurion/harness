//! What each request in a tunnel does, by its header's `op`.

use serde_json::json;

use super::*;

/// Starts the request that opens `stream`. Gives the sender for what the browser sends on it next, for a terminal.
pub(super) fn start(
    app: &AppHandle,
    who: &Who,
    stream: u32,
    msg: Msg,
    replies: mpsc::UnboundedSender<Reply>,
) -> Option<mpsc::UnboundedSender<Msg>> {
    let (app, who) = (app.clone(), who.clone());
    let reply_to = replies.clone();
    let answer = move |msg: Msg| {
        drop(reply_to.send(Reply {
            stream,
            msg,
            end: true,
        }))
    };
    match msg.header["op"].as_str().unwrap_or_default() {
        "call" => {
            let cmd = msg.header["cmd"].as_str().unwrap_or_default().to_string();
            tauri::async_runtime::spawn(
                async move { answer(call(&app, &who, &cmd, &msg.body).await) },
            );
        }
        "attach" => {
            tauri::async_runtime::spawn(async move { answer(attach(&app, &who, msg.body).await) });
        }
        "get" => {
            let path = msg.header["path"].as_str().unwrap_or("/").to_string();
            tauri::async_runtime::spawn(async move { answer(get(&app, &path).await) });
        }
        "terminal" => return terminal(app, who, stream, msg, replies),
        // The page's connection check: an answer means the tunnel still reaches this Mac.
        "ping" => answer(answered(StatusCode::OK, json!({}), [])),
        op => answer(failed(
            StatusCode::BAD_REQUEST,
            &format!("{op} is not something a tunnel can ask for."),
        )),
    }
    None
}

/// An answer with a status, as the browser's `fetch` would get it.
pub(in crate::remote) fn answered(
    status: StatusCode,
    header: serde_json::Value,
    body: impl Into<Vec<u8>>,
) -> Msg {
    let mut header = header;
    header["status"] = status.as_u16().into();
    Msg::new(header, body)
}

pub(in crate::remote) fn failed(status: StatusCode, message: &str) -> Msg {
    answered(
        status,
        json!({}),
        serde_json::Value::from(message).to_string(),
    )
}

async fn get(app: &AppHandle, path: &str) -> Msg {
    let (app, path) = (app.clone(), path.to_string());
    match tauri::async_runtime::spawn_blocking(move || page_file(&app, &path))
        .await
        .ok()
        .flatten()
    {
        Some((bytes, mime)) => answered(StatusCode::OK, json!({ "type": mime }), bytes),
        None => failed(StatusCode::NOT_FOUND, NO_PAGE),
    }
}
