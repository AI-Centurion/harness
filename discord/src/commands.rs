//! Harness's commands: sign in with the token from Discord's page, send a text, mark a conversation read, download a
//! message's file, and unlink. Nothing is sent to Discord but what these commands ask for.

use std::path::PathBuf;

use serde_json::json;

use crate::directory::{text, user_name};
use crate::helper::Helper;
use crate::protocol::{Command, Event, Message};
use crate::rest::{Rest, RestError};
use crate::session::{Session, Token};
use crate::time::{id_now, id_seconds, now};

/// Discord's limit for a message's text, in characters.
const LONGEST_TEXT: usize = 2000;
pub const NOT_ACCEPTED: &str = "Discord did not accept the sign-in. Try again.";

/// Carries out `command` and answers it. The answer never holds the token.
pub fn answer(helper: &Helper, command: Command) {
    let mut answer = Event::answer(command.request, "");
    let result = match command.kind.as_str() {
        "sign_in" => sign_in(helper, &command.token),
        "send" => send(helper, &command),
        "read" => mark_read(helper, &command),
        "download" => download(helper, &command).map(|file| answer.file = file.display().to_string()),
        "unlink" => unlink(helper),
        other => Err(format!("unknown command \"{other}\"")),
    };
    answer.error = result.as_ref().err().cloned().unwrap_or_default();
    helper.output.emit(&answer);
    if command.kind == "unlink" && result.is_ok() {
        helper.stop("");
    }
}

/// Checks the token with Discord, saves it, and lets the start go on with it.
fn sign_in(helper: &Helper, token: &str) -> Result<(), String> {
    if helper.is_signed_in() {
        return Err("Discord is signed in already.".into());
    }
    let token = Token::new(token).ok_or(NOT_ACCEPTED)?;
    let rest = Rest::new(helper.endpoints.clone(), token.clone());
    let me = rest.get("/users/@me").map_err(|e| if e == RestError::SignedOut { NOT_ACCEPTED.to_string() } else { String::from(e) })?;
    let user = me["id"].as_str().ok_or(NOT_ACCEPTED)?.to_string();
    let session = Session { token, user };
    helper.session_file().save(&session)?;
    helper.output.emit(&Event { kind: "linked", ..Event::default() });
    helper.output.emit(&Event { account: user_name(&me), ..Event::state("connecting", "") });
    helper.hand_over(session);
    Ok(())
}

/// Sends the text, and passes it on with the ID Discord gave it, so the gateway's copy of it adds nothing.
fn send(helper: &Helper, c: &Command) -> Result<(), String> {
    if c.text.trim().is_empty() {
        return Err("Type a message first.".into());
    }
    if c.text.chars().count() > LONGEST_TEXT {
        return Err("Discord takes up to 2,000 characters in a message.".into());
    }
    let channel = channel_id(&c.conversation)?;
    let body = json!({ "content": c.text, "nonce": id_now(), "tts": false, "flags": 0 });
    let sent = helper.rest()?.post(&format!("/channels/{channel}/messages"), &body)?;
    let id = text(&sent["id"]);
    let own = helper.known().directory.own.clone();
    let message = Message {
        conversation: c.conversation.clone(),
        sent_at: id_seconds(&id).unwrap_or_else(now),
        id,
        sender: own,
        from_me: true,
        read: true,
        kind: "text".into(),
        text: c.text.clone(),
        ..Message::default()
    };
    helper.output.emit(&Event { messages: vec![message], ..Event::update() });
    Ok(())
}

/// Marks the conversation read in Discord up to its newest message, once the user has read it in Harness, as the other
/// services' helpers do.
fn mark_read(helper: &Helper, c: &Command) -> Result<(), String> {
    let channel = channel_id(&c.conversation)?;
    let newest = helper.known().read_states.get(channel).map(|s| s.read_up_to).unwrap_or(0);
    let ids = c.messages.iter().filter_map(|m| m.id.split('.').next()?.parse::<u64>().ok());
    let Some(last) = ids.max().filter(|&id| id > newest) else { return Ok(()) };
    helper.rest()?.post(&format!("/channels/{channel}/messages/{last}/ack"), &json!({ "token": null }))?;
    helper.known().read_states.entry(channel.into()).or_default().read_up_to = last;
    Ok(())
}

/// The path of the message's file, fetched from Discord the first time. Its address comes from the message afresh, as
/// Discord's file addresses run out after a day.
fn download(helper: &Helper, c: &Command) -> Result<PathBuf, String> {
    let channel = channel_id(&c.conversation)?;
    let message = c.message_id.split('.').next().filter(|id| is_id(id)).ok_or("not a Discord message")?;
    let index: usize = c.service_data.parse().map_err(|_| "This message has no file.")?;
    // Every part is a number, so the name holds nothing from the sender.
    let file = helper.media_folder().join(format!("{channel}_{message}_{index}"));
    if file.exists() {
        return Ok(file);
    }
    let rest = helper.rest()?;
    let around = rest.get(&format!("/channels/{channel}/messages?around={message}&limit=1"))?;
    let found = around.as_array().into_iter().flatten().find(|m| m["id"].as_str() == Some(message)).ok_or("Discord no longer has this message.")?;
    let url = found["attachments"][index]["url"].as_str().ok_or("Discord no longer has this file.")?;
    rest.download(url, &file)?;
    Ok(file)
}

/// Signs this sign-in out of Discord, and erases it and the downloaded files here whether or not Discord answered.
fn unlink(helper: &Helper) -> Result<(), String> {
    if let Ok(rest) = helper.rest()
        && let Err(e) = rest.post("/auth/logout", &json!({ "provider": null, "voip_provider": null }))
        && e != RestError::SignedOut
    {
        log::warn!("could not sign out of Discord: {}", String::from(e));
    }
    helper.set_stopping();
    helper.session_file().erase();
    crate::private_files::remove_folder_if_present(&helper.media_folder());
    Ok(())
}

fn is_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 20 && s.chars().all(|c| c.is_ascii_digit())
}

/// The conversation's channel ID, checked to be one, as it goes into request paths.
fn channel_id(conversation: &str) -> Result<&str, String> {
    if is_id(conversation) { Ok(conversation) } else { Err(format!("not a Discord conversation: {conversation}")) }
}
