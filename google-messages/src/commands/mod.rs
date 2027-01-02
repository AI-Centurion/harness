//! Answering Harness's commands (HARNESS-EXCHANGE.md section 3): exactly one answer each.

pub mod mark_read;
pub mod send;
pub mod send_file;

use std::sync::atomic::Ordering;

use crate::client::Client;
use crate::exchange::{Command, Event, Message as HarnessMessage};
use crate::sign_in::linking::{SignInAnswer, confirm, sign_in, sign_in_check};
use crate::sign_in::pairing::OpeningAnswered;

/// What to do after the answer is sent.
enum Then {
    Nothing,
    ShowEmoji(OpeningAnswered),
    End,
}

/// Answers `command`, then carries on with what follows the answer.
pub fn answer(client: &Client, command: Command) {
    let mut answer = Event::answer(command.request);
    let mut then = Then::Nothing;
    let outcome = match command.kind.as_str() {
        "sign_in" => sign_in(client, command.cookies.clone()).map(|started| match started {
            SignInAnswer::BotCheck(script) => answer.script = script,
            SignInAnswer::EmojiStep(opened) => then = Then::ShowEmoji(opened),
        }),
        "sign_in_check" => {
            sign_in_check(client, &command.result).map(|opened| then = Then::ShowEmoji(opened))
        }
        "unlink" => {
            crate::sign_in::cancel::unpair(client);
            then = Then::End;
            Ok(())
        }
        "send" | "send_file" | "read" | "download" if !client.paired.load(Ordering::SeqCst) => {
            Err("No Google Messages account is linked.".into())
        }
        "send" => send_text(client, &command),
        "send_file" => send_file::send_file(client, &command),
        "read" => mark_read::mark_read(client, &command.conversation, &command.messages),
        "download" => crate::files::download::download(
            client,
            &command.conversation,
            &command.message_id,
            &command.service_data,
        )
        .map(|file| answer.file = file.to_string_lossy().into_owned()),
        other => Err(format!("unknown command \"{other}\"")),
    };
    if let Err(why) = outcome {
        answer.error = why;
    }
    client.output.emit(answer);
    match then {
        Then::Nothing => {}
        Then::ShowEmoji(opened) => confirm(client, opened),
        Then::End => client.end(),
    }
}

fn send_text(client: &Client, command: &Command) -> Result<(), String> {
    if command.text.is_empty() {
        return Err("There is no text to send.".into());
    }
    let shown = HarnessMessage {
        kind: "text".into(),
        text: command.text.clone(),
        ..HarnessMessage::default()
    };
    send::send(
        client,
        send::Outgoing {
            conversation: command.conversation.clone(),
            parts: vec![send::text_part(&command.text)],
            shown,
        },
    )
}
