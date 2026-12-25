//! Following in a shared chat: one person presents what they are looking at, and the others who have the chat open see
//! the same page, everyone's cursors and the lines they draw. This Mac keeps one room per chat and passes messages on;
//! who sent one comes from their connection, never from the message. A guest gets nothing about a project they were
//! not invited to, only that the presenter is on something they can't see (guest_page.rs).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::Connection;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::commands::files::with_worktrees;
use crate::db::shared;
use crate::{with_db, Db};

mod guest_page;
mod messages;
mod room;

use messages::FromPerson;
use room::Room;

/// Cursors and lines wait this long, so many of them go out in one message.
const POINTER_INTERVAL: Duration = Duration::from_millis(100);

/// What sends a message to a person. Dropping it ends their stream.
pub(crate) type SendMessage = Box<dyn Fn(Value) + Send>;

/// Someone joining a chat's room, as their connection names them.
pub(crate) struct Joining {
    pub(crate) name: String,
    /// The login of a person invited to the chat; None for the owner, on any device.
    pub(crate) guest_login: Option<String>,
    /// The Mac's own window. There is one, so when it joins again after a reload it replaces itself.
    pub(crate) mac_window: bool,
    pub(crate) send: SendMessage,
}

/// The rooms by chat id. Lock the database before the rooms, never after.
#[derive(Default, Clone)]
pub(crate) struct FollowSessions(Arc<Mutex<Rooms>>);

#[derive(Default)]
struct Rooms {
    by_chat: HashMap<i64, Room>,
    last_person_id: u64,
}

impl Rooms {
    fn join(&mut self, c: &Connection, chat: i64, joining: Joining) -> Result<u64, String> {
        shared::open_chat(c, chat)?;
        if let Some(login) = &joining.guest_login {
            if !shared::is_guest_of(c, login, chat)? {
                return Err("That is not in any of your chats.".into());
            }
        }
        if joining.mac_window {
            self.by_chat.values_mut().for_each(Room::remove_mac_window);
        }
        self.last_person_id += 1;
        let id = self.last_person_id;
        self.by_chat.entry(chat).or_insert_with(|| Room::new(chat)).join(id, joining);
        self.remove_empty();
        Ok(id)
    }

    fn remove_empty(&mut self) {
        self.by_chat.retain(|_, room| !room.is_empty());
    }
}

impl FollowSessions {
    fn change<T>(&self, f: impl FnOnce(&mut Rooms) -> T) -> T {
        // A panic while the lock was held leaves the rooms usable: every change to them is one whole step.
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Changes chat `chat`'s room, if anyone is in it.
    fn change_room<T>(&self, chat: i64, f: impl FnOnce(&mut Room) -> T) -> Option<T> {
        self.change(|rooms| {
            let answer = rooms.by_chat.get_mut(&chat).map(f);
            rooms.remove_empty();
            answer
        })
    }

    pub(crate) fn leave(&self, chat: i64, person: u64) {
        self.change_room(chat, |room| room.leave(person));
    }

    /// Someone's connection went quiet: they stop presenting or following, and may still come back.
    pub(crate) fn went_quiet(&self, chat: i64, person: u64) {
        self.change_room(chat, |room| room.stop(person));
    }

    /// The chat ended: everyone's stream ends.
    pub(crate) fn end_chat(&self, chat: i64) {
        self.change(|rooms| rooms.by_chat.remove(&chat));
    }

    /// `login` is no longer invited to the chat.
    pub(crate) fn remove_guest(&self, chat: i64, login: &str) {
        self.change_room(chat, |room| room.remove_guest(login));
    }
}

/// Puts someone in chat `chat`'s room. Gives the id their later messages are sent under.
pub(crate) fn join(app: &AppHandle, chat: i64, joining: Joining) -> Result<u64, String> {
    let sessions = app.state::<FollowSessions>();
    with_db(&app.state::<Db>(), |c| sessions.change(|rooms| rooms.join(c, chat, joining)))
}

/// Acts on a message from a person in the room. One that cannot be read, or that they may not send, is dropped.
pub(crate) fn receive(app: &AppHandle, chat: i64, person: u64, message: Value) {
    let Some(message) = messages::read(message) else { return };
    let sessions = app.state::<FollowSessions>();
    if let FromPerson::Pointer(pointer) = message {
        if sessions.change_room(chat, |room| room.point(person, pointer)) == Some(true) {
            send_pointers_soon(app.clone(), chat);
        }
        return;
    }
    let done = with_db(&app.state::<Db>(), |c| {
        sessions.change_room(chat, |room| room.receive(c, person, message, with_worktrees));
        Ok(())
    });
    if let Err(e) = done {
        eprintln!("Could not pass on what the presenter shows: {e}");
    }
}

fn send_pointers_soon(app: AppHandle, chat: i64) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(POINTER_INTERVAL).await;
        let sessions = app.state::<FollowSessions>();
        let sent = with_db(&app.state::<Db>(), |c| {
            sessions.change_room(chat, |room| room.send_pointers(c));
            Ok(())
        });
        if let Err(e) = sent {
            eprintln!("Could not send the cursors of chat {chat}: {e}");
        }
    });
}

#[cfg(test)]
mod tests;
