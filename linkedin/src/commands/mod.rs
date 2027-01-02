//! Harness's commands, each answered once. Only `send` sends anything to LinkedIn's members; `read` tells LinkedIn
//! nothing, so the other person sees no read receipt.

mod download;
mod send;
mod sign_in;

use std::sync::Arc;

use crate::account::Account;
use crate::exchange::{Command, Event};

pub fn answer(account: &Arc<Account>, command: Command) {
    let mut answer = Event::answer(command.request);
    let done = match command.kind.as_str() {
        "sign_in" => sign_in::sign_in(account, &command.cookies),
        "send" => send::send(account, &command.conversation, &command.text),
        "download" => download::download(
            account,
            &command.conversation,
            &command.message_id,
            &command.service_data,
        )
        .map(|file| answer.file = file),
        "read" => Ok(()),
        "unlink" => {
            account.output.emit(Event::answer(command.request));
            account.sign_out("");
            return;
        }
        other => Err(format!("unknown command \"{other}\"")),
    };
    if let Err(why) = done {
        answer.error = why;
    }
    account.output.emit(answer);
}
