//! Terminals in a tunnel, with typing allowed only with full access.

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

/// Opens a terminal on `stream`. Gives the sender for what the browser sends on it next.
pub(super) fn terminal(
    app: AppHandle,
    who: Who,
    stream: u32,
    msg: Msg,
    replies: mpsc::UnboundedSender<Reply>,
) -> Option<mpsc::UnboundedSender<Msg>> {
    let send = move |msg: Msg, end: bool| replies.send(Reply { stream, msg, end }).is_ok();
    if let Err(e) = may_watch_terminals(who.access) {
        send(Msg::new(serde_json::json!({ "error": e }), []), true);
        return None;
    }
    let Ok(open) = serde_json::from_value::<Open>(msg.header) else {
        send(
            Msg::new(
                serde_json::json!({ "error": "The terminal was not named." }),
                [],
            ),
            true,
        );
        return None;
    };
    let (input, inputs) = mpsc::unbounded_channel();
    tauri::async_runtime::spawn(run_terminal(app, who.access, open, inputs, send));
    Some(input)
}

/// Does what `open_terminal`, `write_terminal`, `resize_terminal` and `close_terminal` do for the window, on one
/// stream: the first message is `{"opened":true}` or `{"error": ...}`, then output arrives as messages with an empty
/// header, and input is sent as messages whose header is an `Input`. The terminal closes with the stream, or when the
/// browser sends `{"op":"close"}`. With Read access typed text and new sizes are dropped: the terminal is shown, not
/// used.
// shortcut: write and resize errors after opening are dropped, where the window shows them; send them back if missed.
pub(super) async fn run_terminal(
    app: AppHandle,
    access: Access,
    open: Open,
    mut inputs: mpsc::UnboundedReceiver<Msg>,
    send: impl Fn(Msg, bool) -> bool,
) {
    // An id of its own, so a browser can never reach a terminal the window opened.
    let id = format!("remote-{}", uuid::Uuid::new_v4());
    let terms = app.state::<Terminals>();
    let (tx, mut output) = mpsc::unbounded_channel::<Vec<u8>>();
    if let Err(e) = terms.open(&id, &open.session, open.rows, open.cols, move |bytes| {
        drop(tx.send(bytes))
    }) {
        send(Msg::new(serde_json::json!({ "error": e }), []), true);
        return;
    }
    if send(Msg::new(serde_json::json!({ "opened": true }), []), false) {
        loop {
            tokio::select! {
                bytes = output.recv() => match bytes {
                    Some(b) => if !send(Msg::new(serde_json::json!({}), b), false) { break },
                    None => break,
                },
                msg = inputs.recv() => {
                    let Some(msg) = msg.filter(|m| m.header["op"] != "close") else { break };
                    let Ok(input) = serde_json::from_value::<Input>(msg.header).map(|i| allowed(i, access)) else { break };
                    if let Some(data) = input.data {
                        let _ = terms.write(&id, data.as_bytes());
                    }
                    if let (Some(rows), Some(cols)) = (input.rows, input.cols) {
                        let _ = terms.resize(&id, rows, cols);
                    }
                    if input.ping == Some(true) && !send(Msg::new(serde_json::json!({ "pong": true }), []), false) {
                        break;
                    }
                }
            }
        }
        send(Msg::new(serde_json::json!({}), []), true);
    }
    let _ = terms.close(&id);
}
