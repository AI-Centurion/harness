//! What a messaging conversation's Claude is told: the first message, with the projects and the conversation, and each
//! later batch of unseen messages. The messages are fenced as data from other people.

use std::collections::HashMap;

use super::store::{Conversation, Message};
use crate::conversation_projects::{self, ConversationProject};
use crate::prompts;

const FIRST: &str = prompts::text(include_str!("../../../prompts/messages/messaging-claude.md"));
const UNSEEN: &str = prompts::text(include_str!("../../../prompts/messages/messaging-unseen.md"));

/// The paths of the messages' downloaded photos and documents, by message id.
pub type FilePaths = HashMap<i64, String>;

pub fn first_message(service: &str, conversation: &Conversation, projects: &[ConversationProject], messages: &[Message], files: &FilePaths) -> String {
    let group = if conversation.group { "the group " } else { "" };
    let who = format!("{group}{}", one_line(&conversation.name));
    prompts::fill(FIRST, &[("service", service), ("who", &who), ("projects", &conversation_projects::lines(projects)), ("conversation", &fenced(messages, files))])
}

pub fn unseen_message(messages: &[Message], files: &FilePaths) -> String {
    prompts::fill(UNSEEN, &[("conversation", &fenced(messages, files))])
}

/// The messages between the CHAT markers, each as `name: text`, with a line for what is attached.
fn fenced(messages: &[Message], files: &FilePaths) -> String {
    let line = |m: &Message| {
        let sender = if m.from_me { "Me".into() } else { one_line(&m.sender) };
        if m.deleted {
            return format!("{sender}: [message deleted]\n");
        }
        let attached = match (m.kind.as_str(), files.get(&m.id)) {
            ("text", _) => String::new(),
            (kind, Some(path)) => format!("  [{kind} {}: {path}]\n", one_line(&m.file_name)),
            (kind, None) => format!("  [{kind} {}: not included]\n", one_line(&m.file_name)),
        };
        format!("{sender}: {}\n{attached}", defang(&m.text))
    };
    format!("<<<CHAT\n{}CHAT>>>", messages.iter().map(line).collect::<String>())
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
