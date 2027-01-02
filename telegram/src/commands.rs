//! Harness's commands: send a text, mark a conversation read, download a message's file, give the two-step password,
//! and unlink. Nothing is sent to Telegram but what these commands ask for.

use std::path::PathBuf;
use std::time::Duration;

use crate::account::{Account, PasswordCheck};
use crate::connection::now;
use crate::helper::{Helper, LinkStep};
use crate::names::chat_of;
use crate::protocol::{Command, Event, Message};

pub const WRONG_PASSWORD: &str = "That password is not right. Try again.";

/// Carries out `command` and answers it.
pub async fn answer<A: Account>(helper: &Helper<A>, command: Command) {
    let mut answer = Event { kind: "answer", request: command.request, ..Event::default() };
    let done = tokio::time::timeout(Duration::from_secs(90), async {
        match command.kind.as_str() {
            "send" => send(helper, &command).await,
            "read" => helper.account.mark_read(chat_of(&command.conversation)?).await,
            "download" => download(helper, &command).await.map(|file| answer.file = file.display().to_string()),
            "password" => check_password(helper, &command.text).await,
            "unlink" => helper.account.sign_out().await,
            other => Err(format!("unknown command \"{other}\"")),
        }
    });
    let result = done.await.unwrap_or_else(|_| Err("Telegram did not answer in time.".into()));
    answer.error = result.as_ref().err().cloned().unwrap_or_default();
    helper.output.emit(&answer);
    if command.kind == "unlink" && result.is_ok() {
        helper.stop("");
    }
}

async fn send<A: Account>(helper: &Helper<A>, c: &Command) -> Result<(), String> {
    let sent = helper.account.send(chat_of(&c.conversation)?, &c.text).await?;
    let own = helper.own.get().cloned().unwrap_or_default();
    let message = Message {
        conversation: c.conversation.clone(),
        id: sent.id.to_string(),
        sender: own,
        from_me: true,
        read: true,
        kind: "text".into(),
        text: c.text.clone(),
        sent_at: if sent.date > 0 { sent.date.into() } else { now() },
        ..Message::default()
    };
    helper.output.emit(&Event { messages: vec![message], ..Event::update() });
    Ok(())
}

/// The path of the message's file, fetched from Telegram the first time.
async fn download<A: Account>(helper: &Helper<A>, c: &Command) -> Result<PathBuf, String> {
    let chat = chat_of(&c.conversation)?;
    let id: i32 = c.message_id.parse().map_err(|_| format!("not a Telegram message: {}", c.message_id))?;
    // Both parts are numbers, so the name holds nothing from the sender.
    let file = helper.folder.join("media").join(format!("{}_{id}", c.conversation));
    if file.exists() {
        return Ok(file);
    }
    let partial = file.with_extension("part");
    helper.account.download(chat, id, &partial).await?;
    std::fs::rename(&partial, &file).map_err(|e| e.to_string())?;
    Ok(file)
}

/// A wrong password is answered as an error, and the helper keeps waiting for the right one.
async fn check_password<A: Account>(helper: &Helper<A>, password: &str) -> Result<(), String> {
    if helper.link_step() != LinkStep::Password {
        return Err("Telegram is not asking for the password now.".into());
    }
    match helper.account.check_password(password).await {
        PasswordCheck::Right => {
            helper.password_accepted.notify_one();
            Ok(())
        }
        PasswordCheck::Wrong => Err(WRONG_PASSWORD.into()),
        PasswordCheck::Failed(e) => Err(e),
    }
}
