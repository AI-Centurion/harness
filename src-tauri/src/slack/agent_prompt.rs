//! What a Slack thread's Claude is told: the first message, with the projects, the user's voice and the whole
//! conversation, and each later batch of unseen messages. Slack text is fenced as data from other people; each image
//! is a line with the path of its downloaded copy, for Claude to read.

use std::collections::HashMap;

use crate::db::{SlackMessage, SlackThread, REPLY_CHANNEL};
use crate::prompts;

const FIRST: &str = prompts::text(include_str!("../../../prompts/messages/slack-agent.md"));
const UNSEEN: &str = prompts::text(include_str!("../../../prompts/messages/slack-unseen.md"));

/// A project the thread is about, and the folders of its contexts.
pub struct Project {
    pub name: String,
    pub folders: Vec<String>,
}

/// The paths of the messages' downloaded images, by Slack file id (images.rs `paths`).
pub type ImagePaths = HashMap<String, String>;

pub fn first_message(
    thread: &SlackThread,
    projects: &[Project],
    voice: Option<&str>,
    messages: &[SlackMessage],
    images: &ImagePaths,
) -> String {
    let place = if thread.in_thread {
        format!("a thread in {}", thread.channel_name)
    } else {
        thread.channel_name.clone()
    };
    let reply_to = if thread.reply_to == REPLY_CHANNEL {
        "the channel"
    } else {
        "the thread"
    };
    let voice = voice
        .filter(|v| !v.trim().is_empty())
        .unwrap_or("No guide to my voice yet: keep replies short and plain.");
    let what = if thread.mention_only {
        "the message that mentions me in a Slack conversation"
    } else {
        "a Slack conversation"
    };
    let vars = [
        ("what", what),
        ("place", place.as_str()),
        ("reply_to", reply_to),
        ("projects", &project_lines(projects)),
        ("voice", voice),
        ("conversation", &fenced(messages, images)),
    ];
    prompts::fill(FIRST, &vars)
}

pub fn unseen_message(messages: &[SlackMessage], images: &ImagePaths) -> String {
    prompts::fill(UNSEEN, &[("conversation", &fenced(messages, images))])
}

fn project_lines(projects: &[Project]) -> String {
    let line = |p: &Project| {
        if p.folders.is_empty() {
            format!("- {}", p.name)
        } else {
            format!("- {}: {}", p.name, p.folders.join(", "))
        }
    };
    projects.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// The messages between the SLACK markers, each as `name: text` and a line per image, with a closing marker inside
/// one broken up.
fn fenced(messages: &[SlackMessage], images: &ImagePaths) -> String {
    let defang = |s: &str| s.replace("SLACK>>>", "SLACK> > >");
    let image = |f: &crate::db::SlackFile| match images.get(&f.id) {
        Some(path) => format!("  [image {}: {path}]\n", defang(&f.name)),
        None => format!("  [image {}: could not be downloaded]\n", defang(&f.name)),
    };
    let message = |m: &SlackMessage| {
        format!(
            "{}: {}\n{}",
            m.name,
            defang(&m.text),
            m.files.iter().map(image).collect::<String>()
        )
    };
    format!(
        "<<<SLACK\n{}SLACK>>>",
        messages.iter().map(message).collect::<String>()
    )
}

/// The messages after `seen_ts`, all of them when Claude has seen none. Slack's ts sort as text.
pub fn unseen<'a>(messages: &'a [SlackMessage], seen_ts: Option<&str>) -> &'a [SlackMessage] {
    let from = seen_ts.map_or(0, |seen| {
        messages.partition_point(|m| m.ts.as_str() <= seen)
    });
    &messages[from..]
}
