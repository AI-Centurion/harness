//! What the gateway's events change: the account's state, what the helper knows, and the updates Harness gets.

use std::sync::Arc;

use serde_json::Value;

use crate::directory::{text, ChannelKind};
use crate::helper::Helper;
use crate::history;
use crate::known::{my_roles, Known};
use crate::messages::{edit_of, translate};
use crate::mutes::Mutes;
use crate::protocol::{Edit, Event, Mute, ReadUpTo};
use crate::time::{id_seconds, now};

/// Handles the gateway event `name` with data `d`. `newly_linked`: whether the account was linked in this run, so its
/// first READY brings each recent conversation's older messages.
pub fn on_event(helper: &Arc<Helper>, name: &str, d: &Value, newly_linked: bool) {
    match name {
        "READY" => ready(helper, d, newly_linked),
        "RESUMED" => {
            let account = helper.known().directory.own_name.clone();
            helper.output.emit(&Event { account, ..Event::state("connected", "") });
        }
        "MESSAGE_CREATE" => new_message(helper, d),
        "MESSAGE_UPDATE" => {
            let edit = edit_of(d, &helper.known().directory);
            helper.output.update(Event { edits: edit.into_iter().collect(), ..Event::update() });
        }
        "MESSAGE_DELETE" => deleted(helper, d),
        "MESSAGE_ACK" => {
            let at = id_seconds(&text(&d["message_id"])).unwrap_or_else(now);
            helper.output.update(Event { read_up_to: vec![ReadUpTo { conversation: text(&d["channel_id"]), at }], ..Event::update() });
        }
        "CHANNEL_CREATE" | "CHANNEL_UPDATE" | "THREAD_CREATE" | "THREAD_UPDATE" => channel_changed(helper, d, name.ends_with("UPDATE")),
        "THREAD_LIST_SYNC" => {
            let mut known = helper.known();
            let guild = text(&d["guild_id"]);
            for thread in d["threads"].as_array().into_iter().flatten() {
                known.directory.learn_server_channel(thread, &guild);
            }
        }
        "GUILD_CREATE" => {
            let mut known = helper.known();
            let roles = my_roles(d["members"].as_array().into_iter().flatten(), &known.directory.own.clone());
            known.learn_guild(d, roles);
        }
        "GUILD_MEMBER_UPDATE" => member_changed(helper, d),
        "USER_GUILD_SETTINGS_UPDATE" => mutes_changed(helper, d),
        _ => {}
    }
}

fn ready(helper: &Arc<Helper>, d: &Value, newly_linked: bool) {
    let known = Known::from_ready(d);
    let account = known.directory.own_name.clone();
    *helper.known() = known;
    helper.output.emit(&Event { account, ..Event::state("connected", "") });
    let helper = helper.clone();
    // On a thread of its own, so the gateway's heartbeats go on while Discord's rate limits are waited out.
    std::thread::spawn(move || history::after_ready(&helper, newly_linked));
}

fn new_message(helper: &Arc<Helper>, d: &Value) {
    let mut known = helper.known();
    let channel = text(&d["channel_id"]);
    if known.directory.channel(&channel).is_none()
        && let Some(guild) = d["guild_id"].as_str()
    {
        known.directory.learn_server_channel(&serde_json::json!({ "id": channel }), guild);
    }
    let Some((messages, people)) = translate(d, &mut known.directory, false) else { return };
    known.note_author(&text(&d["id"]), &text(&d["author"]["id"]));
    let muted = known.mutes.is_muted(&known.directory, &channel, now());
    let conversation = known.directory.conversation(&channel, Some(muted));
    let is_server = known.directory.channel(&channel).is_some_and(|c| matches!(c.kind, ChannelKind::Server { .. }));
    let calls_on_me = messages.first().is_some_and(|m| m.opens_tab && !m.from_me);
    drop(known);
    helper.output.update(Event { people, conversations: vec![conversation], messages, ..Event::update() });
    if is_server && calls_on_me {
        let (helper, id) = (helper.clone(), text(&d["id"]));
        std::thread::spawn(move || history::before_mention(&helper, &channel, &id));
    }
}

fn deleted(helper: &Helper, d: &Value) {
    let known = helper.known();
    let id = text(&d["id"]);
    let Some(sender) = known.author_of(&id).map(String::from) else { return };
    let from_me = sender == known.directory.own;
    drop(known);
    let edit = Edit { conversation: text(&d["channel_id"]), id, sender, from_me, text: String::new(), deleted: true };
    helper.output.update(Event { edits: vec![edit], ..Event::update() });
}

/// A new or renamed channel. A rename reaches Harness's copy of the conversation, if it has one.
fn channel_changed(helper: &Helper, d: &Value, renamed: bool) {
    let mut known = helper.known();
    known.directory.learn_channel(d);
    if !renamed {
        return;
    }
    let id = text(&d["id"]);
    let muted = known.mutes.is_muted(&known.directory, &id, now());
    let conversation = known.directory.conversation(&id, Some(muted));
    drop(known);
    helper.output.update(Event { conversations: vec![conversation], ..Event::update() });
}

/// The user's roles changed in a server, which changes what is a mention of them.
fn member_changed(helper: &Helper, d: &Value) {
    let mut known = helper.known();
    if d["user"]["id"].as_str() != Some(known.directory.own.as_str()) {
        return;
    }
    let roles = d["roles"].as_array().into_iter().flatten().filter_map(|r| r.as_str().map(String::from)).collect();
    known.directory.set_my_roles(&text(&d["guild_id"]), roles);
}

/// The user changed a server's, a channel's or a private channel's mute in Discord.
fn mutes_changed(helper: &Helper, d: &Value) {
    let mut known = helper.known();
    let server = known.mutes.learn(d);
    let at = now();
    let mutes = Mutes::channels_of(&known.directory, &server)
        .into_iter()
        .map(|channel| Mute { muted: known.mutes.is_muted(&known.directory, &channel, at), conversation: channel })
        .collect();
    drop(known);
    helper.output.update(Event { mutes, ..Event::update() });
}
