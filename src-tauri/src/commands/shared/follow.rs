//! The Mac window's way into a chat's follow session (follow.rs); phones and guests have a tunnel stream for it
//! (remote/follow.rs).

use serde_json::Value;
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use super::owner_name;
use crate::follow::{self, FollowSessions, Joining};

/// Joins chat `chat`'s follow session. Gives the id to send under; what the others do arrives on `on_message`.
#[tauri::command(async)]
pub(crate) fn join_follow_session(app: AppHandle, chat: i64, on_message: Channel<Value>) -> Result<u64, String> {
    let send = Box::new(move |message| drop(on_message.send(message)));
    follow::join(&app, chat, Joining { name: owner_name(crate::remote::owner_name()), guest_login: None, mac_window: true, send })
}

#[tauri::command(async)]
pub(crate) fn send_to_follow_session(app: AppHandle, chat: i64, person: u64, message: Value) {
    follow::receive(&app, chat, person, message);
}

#[tauri::command(async)]
pub(crate) fn leave_follow_session(sessions: State<FollowSessions>, chat: i64, person: u64) {
    sessions.leave(chat, person);
}
