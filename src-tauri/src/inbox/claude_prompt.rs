//! What a messaging conversation's Claude is told: the first message, with the projects and the conversation, and each
//! later batch of unseen messages. The messages are fenced as data from other people.

use std::collections::HashMap;

use super::email::{Email, Person};
use super::store::{Conversation, Message};
use crate::conversation_projects::{self, ConversationProject};
use crate::prompts;

const FIRST: &str = prompts::text(include_str!("../../../prompts/messages/messaging-claude.md"));
const UNSEEN: &str = prompts::text(include_str!("../../../prompts/messages/messaging-unseen.md"));

/// The paths of the messages' downloaded photos and documents, by message id and the file's place in `attached_files`.
pub type FilePaths = HashMap<(i64, usize), String>;

pub fn first_message(service: &str, conversation: &Conversation, projects: &[ConversationProject], messages: &[Message], files: &FilePaths) -> String {
    let name = one_line(&conversation.name);
    let which = match messages.first() {
        Some(Message { email: Some(_), .. }) => format!("\"{name}\""),
        _ if conversation.group => format!("with the group {name}"),
        _ => format!("with {name}"),
    };
    let quoted = messages.first().and_then(|m| m.email.as_ref()).map(|e| e.quoted.as_str()).filter(|q| !q.is_empty());
    // What came before the user was in the thread; any later quote repeats an email that is given itself.
    let before = quoted.map(|q| format!("[emails before the first one, as it quotes them]\n{}\n\n", defang(q))).unwrap_or_default();
    prompts::fill(FIRST, &[("service", service), ("which", &which), ("projects", &conversation_projects::lines(projects)), ("conversation", &fenced(&before, messages, files))])
}

pub fn unseen_message(messages: &[Message], files: &FilePaths) -> String {
    prompts::fill(UNSEEN, &[("conversation", &fenced("", messages, files))])
}

/// The kind and name of each file that came with the message: one at most, unless it is an email.
pub fn attached_files(m: &Message) -> Vec<(&str, &str)> {
    match &m.email {
        _ if m.deleted => vec![],
        Some(email) => email.attachments.iter().map(|a| ("document", a.file_name.as_str())).collect(),
        None if m.kind == "text" => vec![],
        None => vec![(&m.kind, &m.file_name)],
    }
}

/// `before` and the messages between the CHAT markers, each message as `name: text`, with a line for each attached file.
fn fenced(before: &str, messages: &[Message], files: &FilePaths) -> String {
    let line = |m: &Message| {
        let sender = if m.from_me { "Me".into() } else { one_line(&m.sender) };
        if m.deleted {
            return format!("{sender}: [message deleted]\n");
        }
        let to = m.email.as_ref().map(|e| format!(" (to {})", recipients(e))).unwrap_or_default();
        let attached = attached_files(m).into_iter().enumerate().map(|(index, (kind, name))| {
            let path = files.get(&(m.id, index)).map_or("not included", String::as_str);
            format!("  [{kind} {}: {path}]\n", one_line(name))
        });
        format!("{sender}{to}: {}\n{}", defang(&m.text), attached.collect::<String>())
    };
    format!("<<<CHAT\n{before}{}CHAT>>>", messages.iter().map(line).collect::<String>())
}

fn recipients(email: &Email) -> String {
    let name = |p: &Person| if p.me { "me".into() } else { one_line(if p.name.is_empty() { &p.address } else { &p.name }) };
    email.recipients.iter().map(name).collect::<Vec<_>>().join(", ")
}

/// `text` with a closing marker inside it broken up, so no message can end the fence.
fn defang(text: &str) -> String {
    text.replace("CHAT>>>", "CHAT> > >")
}

/// A name someone else chose, kept to one line so that it cannot pass for a message or end the fence.
fn one_line(name: &str) -> String {
    defang(&name.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
#[path = "claude_prompt_tests.rs"]
mod tests;
