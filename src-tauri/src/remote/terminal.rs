//! Terminal WebSockets, with typing allowed only with write access.

use super::*;

#[derive(serde::Deserialize)]
pub(super) struct Open {
    session: String,
    rows: u16,
    cols: u16,
}

/// Input from the phone's terminal: typed text, a new size, or a ping the page sends on becoming visible to learn
/// whether the socket still reaches the Mac (answered with `{"pong":true}`).
#[derive(Debug, PartialEq, serde::Deserialize)]
pub(super) struct Input {
    pub(super) data: Option<String>,
    pub(super) ping: Option<bool>,
    pub(super) rows: Option<u16>,
    pub(super) cols: Option<u16>,
}

/// What of `input` the caller may do: with Read access only the ping.
pub(super) fn allowed(input: Input, access: Access) -> Input {
    match access {
        Access::Full => input,
        _ => Input {
            data: None,
            rows: None,
            cols: None,
            ..input
        },
    }
}

/// Terminals show anything on the Mac, so only the owner's own devices may watch them.
pub(super) fn may_watch_terminals(access: Access) -> Result<(), &'static str> {
    match access {
        Access::None => Err("This device has no access."),
        Access::Guest => Err("Terminals are not open to people invited to a chat."),
        Access::Read | Access::Full => Ok(()),
    }
}

pub(super) async fn terminal(
    State(s): State<Server>,
    Extension(who): Extension<Who>,
    Query(open): Query<Open>,
    ws: WebSocketUpgrade,
) -> Response {
    if let Err(e) = may_watch_terminals(who.access) {
        return reply(StatusCode::FORBIDDEN, e);
    }
    ws.on_upgrade(move |socket| run_terminal(s.app, who.access, open, socket))
}

/// Does what `open_terminal`, `write_terminal`, `resize_terminal` and `close_terminal` do for the window, over one
/// socket: the first message is `{}` or `{"error": ...}`, then output arrives as binary messages and input is sent
/// as JSON text. The terminal closes with the socket. With Read access typed text and new sizes are dropped: the
/// terminal is shown, not used.
// shortcut: write and resize errors after opening are dropped, where the window shows them; send them back if missed.
pub(super) async fn run_terminal(
    app: AppHandle,
    access: Access,
    open: Open,
    mut socket: WebSocket,
) {
    // An id of its own, so a phone can never reach a terminal the window opened.
    let id = format!("remote-{}", uuid::Uuid::new_v4());
    let terms = app.state::<Terminals>();
    let (tx, mut output) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    let opened = terms.open(&id, &open.session, open.rows, open.cols, move |bytes| {
        drop(tx.send(bytes))
    });
    let first = match &opened {
        Ok(()) => serde_json::json!({}),
        Err(e) => serde_json::json!({ "error": e }),
    };
    let mut epoch = app.state::<Remote>().epoch.subscribe();
    if socket
        .send(Message::Text(first.to_string().into()))
        .await
        .is_ok()
        && opened.is_ok()
    {
        loop {
            tokio::select! {
                bytes = output.recv() => match bytes {
                    Some(b) => if socket.send(Message::Binary(b.into())).await.is_err() { break },
                    None => break,
                },
                msg = socket.recv() => match msg {
                    Some(Ok(Message::Text(text))) => {
                        let Ok(input) = serde_json::from_str::<Input>(&text).map(|i| allowed(i, access)) else { break };
                        if let Some(data) = input.data {
                            let _ = terms.write(&id, data.as_bytes());
                        }
                        if let (Some(rows), Some(cols)) = (input.rows, input.cols) {
                            let _ = terms.resize(&id, rows, cols);
                        }
                        if input.ping == Some(true)
                            && socket.send(Message::Text(r#"{"pong":true}"#.into())).await.is_err()
                        {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => {}
                },
                _ = epoch.changed() => break,
            }
        }
    }
    let _ = terms.close(&id);
}
