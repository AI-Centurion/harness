//! A chat's follow session (follow.rs) on one stream of a tunnel.

use super::*;
use crate::follow::{self, FollowSessions, Joining};

/// The page sends something this often while its person presents or follows (src/follow/connection.ts), so a longer
/// silence means the connection is gone, which the relay may take minutes to notice.
const QUIET: Duration = Duration::from_secs(40);

/// Joins the chat named in `msg`'s header on `stream`. Gives the sender for what the browser sends on it next: each
/// message is one for `follow::receive`, and the stream's end or the tunnel's leaves the session.
pub(super) fn follow(app: AppHandle, who: Who, stream: u32, msg: Msg, replies: mpsc::UnboundedSender<Reply>) -> Option<mpsc::UnboundedSender<Msg>> {
    let chat = msg.header["chat"].as_i64().unwrap_or_default();
    let (messages, mut outbox) = mpsc::unbounded_channel();
    let joining = joining(&who, crate::commands::shared::owner_name(owner_name()), Box::new(move |message| drop(messages.send(message))));
    let person = match follow::join(&app, chat, joining) {
        Ok(person) => person,
        Err(e) => {
            let _ = replies.send(Reply { stream, msg: Msg::new(serde_json::json!({ "error": e }), []), end: true });
            return None;
        }
    };
    let (input, mut inputs) = mpsc::unbounded_channel::<Msg>();
    tauri::async_runtime::spawn(async move {
        let sessions = app.state::<FollowSessions>();
        let send = |header, end| replies.send(Reply { stream, msg: Msg::new(header, []), end }).is_ok();
        loop {
            tokio::select! {
                message = outbox.recv() => match message {
                    Some(m) => if !send(m, false) { break },
                    // The chat ended, or they are no longer invited.
                    None => break,
                },
                msg = tokio::time::timeout(QUIET, inputs.recv()) => match msg {
                    Ok(Some(msg)) => follow::receive(&app, chat, person, msg.header),
                    Ok(None) => break,
                    Err(_) => sessions.went_quiet(chat, person),
                },
            }
        }
        sessions.leave(chat, person);
        send(serde_json::json!({}), true);
    });
    Some(input)
}

/// Who joins, from their connection: an invited person by their own name, and any other device as the owner's.
fn joining(who: &Who, owner: String, send: follow::SendMessage) -> Joining {
    let guest = who.access == Access::Guest;
    Joining {
        name: if guest { who.peer.name.clone() } else { owner },
        guest_login: guest.then(|| guest_login(who)),
        mac_window: false,
        send,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_invited_person_joins_as_a_guest_under_their_own_name() {
        let who = |access| Who { access, peer: Peer { key: "key".into(), name: "Daniel".into() } };
        let joined = |access| {
            let j = joining(&who(access), "Will".into(), Box::new(|_| {}));
            (j.name, j.guest_login, j.mac_window)
        };
        assert_eq!(joined(Access::Guest), ("Daniel".into(), Some("key".into()), false));
        assert_eq!(joined(Access::Read), ("Will".into(), None, false));
        assert_eq!(joined(Access::Full), ("Will".into(), None, false));
    }
}
