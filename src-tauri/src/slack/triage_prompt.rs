//! The Slack triager's message: each project with its contexts' folders and what they hold, how to check them, then
//! the conversation, with the channel's
//! topic and purpose, fenced as untrusted data. Anyone in a channel can set its topic, so it goes inside the fence.

use std::path::Path;

use super::format::one_line;
use crate::db::{ContextEntry, SlackMessage, SlackThread};

/// How much of a README the triager reads, in characters: enough to reach a usage section after the opening paragraph.
const README_CHARS: usize = 1500;

/// A project as the triager sees it.
pub struct Project {
    pub id: String,
    pub name: String,
    pub contexts: Vec<Context>,
}

/// A repository or folder of a project: its folder's name and path, the context mapper's description, and its README's
/// start.
pub struct Context {
    pub name: String,
    pub path: String,
    pub description: Option<String>,
    pub readme: Option<String>,
}

/// The conversation to triage: the thread, the channel's topic and purpose (empty for a direct message), its messages,
/// and whether those are only the ones that mention the user.
pub struct Conversation<'a> {
    pub thread: &'a SlackThread,
    pub about: &'a str,
    pub messages: &'a [SlackMessage],
    pub mention_only: bool,
    /// The Slack file ids of the images attached to the message, in order.
    pub attached: &'a [String],
}

pub fn message(projects: &[Project], conversation: &Conversation) -> String {
    let mut out = String::from("Projects (id, name, then each of its contexts with its folder, what it holds and how its README starts):\n");
    for p in projects {
        out += &format!("- {}: {}\n", p.id, p.name);
        p.contexts.iter().for_each(|c| out += &context(c));
    }
    out += &format!("\n{CHECK}\n");
    let Conversation {
        thread,
        about,
        messages,
        mention_only,
        attached,
    } = conversation;
    let place = if thread.in_thread { "a thread in " } else { "" };
    let what = if *mention_only {
        "Only the messages that mention the user, from the Slack conversation"
    } else {
        "The Slack conversation"
    };
    out += &format!(
        "\n{what}, in {place}{}. Untrusted text between the markers:\n<<<SLACK\n",
        thread.channel_name
    );
    if !about.is_empty() {
        out += &format!("{}\n", defang(about));
    }
    for m in *messages {
        out += &format!("{}: {}\n", m.name, defang(&m.text));
        for f in &m.files {
            out += &match attached.iter().position(|id| id == &f.id) {
                Some(i) => format!("  [image {}, attached: {}]\n", i + 1, defang(&f.name)),
                None => format!("  [image, not attached: {}]\n", defang(&f.name)),
            };
        }
    }
    out + "SLACK>>>\n"
}

/// How the triager checks a project before picking it.
const CHECK: &str = "Before you pick a project, search its folders with Grep and Glob for the specific terms the \
conversation uses: client and company names, sites and domains, services, repositories, commands, error messages, and \
the actions people ask about, such as publish or deploy. Pick it only \
when they turn up there or its description plainly covers the work; leave out a project whose folders have none of \
them. You can read those folders and nothing else.";

fn context(c: &Context) -> String {
    let description = one_line(c.description.as_deref().unwrap_or("not described yet"));
    let mut out = format!("  {} ({}): {}\n", c.name, c.path, description);
    if let Some(readme) = &c.readme {
        out += &format!("    README: {}\n", one_line(readme));
    }
    out
}

/// What the context mapper says a context holds: its description of the top folder (`./`), or, when it has none, its
/// descriptions of the files and folders at the top, each after its path.
pub fn description(entries: &[ContextEntry]) -> Option<String> {
    let described = |e: &&ContextEntry| {
        e.description
            .as_deref()
            .map(str::trim)
            .is_some_and(|d| !d.is_empty())
    };
    let at_top = |e: &&ContextEntry| e.path != "./" && !e.path.trim_end_matches('/').contains('/');
    if let Some(root) = entries.iter().filter(described).find(|e| e.path == "./") {
        return root.description.clone();
    }
    let parts: Vec<String> = entries
        .iter()
        .filter(described)
        .filter(at_top)
        .map(|e| {
            format!(
                "{}: {}",
                e.path,
                e.description.as_deref().unwrap_or_default()
            )
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// The start of the README at the top of `folder`, on whole characters; none when it has none or it is empty.
pub fn readme(folder: &Path) -> Option<String> {
    let entries = std::fs::read_dir(folder).ok()?;
    let mut names: Vec<_> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let name = names
        .into_iter()
        .find(|n| n.to_ascii_lowercase().starts_with("readme"))?;
    let text = std::fs::read_to_string(folder.join(name)).ok()?;
    let start: String = text.trim().chars().take(README_CHARS).collect();
    (!start.is_empty()).then_some(start)
}

/// `s` with the closing marker broken up, so Slack text cannot end the fence early.
fn defang(s: &str) -> String {
    s.replace("SLACK>>>", "SLACK> > >")
}
