//! The Ignore button of a Slack tab: ignores the app or person a direct message is with, or elsewhere the sender of the
//! first message that calls on the user (`ignored_senders`), and ends the tab. The Slack tab names the same sender.

use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::ignored_senders::{self, IgnoredSender};
use super::{agent, api, store, token};
use crate::db::{self, SlackMessage, SlackThread};
use crate::{with_db, Db};

/// Ignores the sender of the tab `id` and ends the tab.
pub fn sender_of_tab(app: &AppHandle, id: i64) -> Result<(), String> {
    let db = app.state::<Db>();
    add_sender_of_tab(&db, id, &mut |channel| direct_message_with(&token::access(&db)?, channel))?;
    agent::end(app, id)
}

/// Adds the sender of the tab `id` to the signed-in workspace's ignored senders. `with_whom` gives the user ID of
/// whom a direct message's channel is with.
pub fn add_sender_of_tab(db: &Db, id: i64, with_whom: &mut dyn FnMut(&str) -> Result<String, String>) -> Result<(), String> {
    let Some(workspace) = with_db(db, store::status)?.workspace else { return Err("Sign in to Slack first.".into()) };
    let thread = with_db(db, |c| db::slack_thread(c, id))?;
    let sender = if is_one_to_one(&thread) {
        IgnoredSender { user_id: with_whom(&thread.channel)?, name: thread.channel_name.clone() }
    } else {
        let messages = with_db(db, |c| db::slack_messages(c, id))?;
        first_caller(&messages, &workspace.user_id).ok_or("No message here calls on you, so there is no sender to ignore.")?
    };
    with_db(db, |c| ignored_senders::add(c, &workspace.team_id, sender)).map(|_| ())
}

/// Whether `thread` is a direct message with one app or person, whose Slack IDs start with D, not a group message.
pub fn is_one_to_one(thread: &SlackThread) -> bool {
    thread.direct && thread.channel.starts_with('D')
}

/// The sender of the first of `messages` that calls on the user `me`, when Slack named them.
pub fn first_caller(messages: &[SlackMessage], me: &str) -> Option<IgnoredSender> {
    let caller = messages.iter().find(|m| m.mention && !m.user.is_empty() && m.user != me)?;
    Some(IgnoredSender { user_id: caller.user.clone(), name: caller.name.clone() })
}

/// The user ID of the app or person the direct message `channel` is with.
fn direct_message_with(token: &str, channel: &str) -> Result<String, String> {
    other_user(&api::call("conversations.info", Some(token), &[("channel", channel)])?)
}

/// The user ID of whom the direct message in a `conversations.info` answer is with.
pub fn other_user(v: &Value) -> Result<String, String> {
    let user = api::text(&v["channel"]["user"]);
    if user.is_empty() { Err("Slack did not say who this direct message is with.".into()) } else { Ok(user) }
}
