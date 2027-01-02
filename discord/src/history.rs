//! Older messages, fetched only where reading needs them. Right after linking: the newest messages of the most recent
//! direct and group messages. At each later start: what came while Harness was not running, in the direct and group
//! messages the user has not read and the server channels where they were mentioned. Before a server mention: the
//! messages just before it, so its tab shows what it answers.

use crate::directory::ChannelKind;
use crate::helper::Helper;
use crate::messages::translate;
use crate::protocol::Event;
use crate::time::now;

/// How many recent conversations are fetched after linking, and how many of each one's messages.
pub const CONVERSATIONS_AFTER_LINKING: usize = 20;
pub const MESSAGES_AFTER_LINKING: usize = 20;
/// At most this many conversations are caught up at a start, with up to 50 messages each.
pub const CONVERSATIONS_CAUGHT_UP: usize = 25;
const MESSAGES_CAUGHT_UP: usize = 50;
/// How many messages before a server mention come with it.
pub const MESSAGES_BEFORE_MENTION: usize = 10;

/// A channel to fetch, and from which message on: None for its newest.
struct Fetch {
    channel: String,
    after: Option<u64>,
}

pub fn after_ready(helper: &Helper, newly_linked: bool) {
    for fetch in to_fetch(helper, newly_linked) {
        let query = match fetch.after {
            Some(after) => format!("after={after}&limit={MESSAGES_CAUGHT_UP}"),
            None => format!("limit={MESSAGES_AFTER_LINKING}"),
        };
        // Right after linking, nothing fetched is new; what came while Harness was off is.
        let update = if newly_linked { Event::history() } else { Event::update() };
        if let Err(e) = fetch_into(helper, &fetch.channel, &query, update) {
            log::warn!("could not fetch older Discord messages: {e}");
        }
        if helper.is_stopping() {
            return;
        }
    }
}

/// The messages just before the server mention `id`, as older ones.
pub fn before_mention(helper: &Helper, channel: &str, id: &str) {
    if let Err(e) = fetch_into(helper, channel, &format!("before={id}&limit={MESSAGES_BEFORE_MENTION}"), Event::history()) {
        log::warn!("could not fetch the messages before a mention: {e}");
    }
}

/// Which channels to fetch after READY, the most recent first.
fn to_fetch(helper: &Helper, newly_linked: bool) -> Vec<Fetch> {
    let known = helper.known();
    let mut channels: Vec<(&String, &u64)> = known.newest.iter().filter(|(_, newest)| **newest > 0).collect();
    channels.sort_by(|a, b| b.1.cmp(a.1));
    let is_private = |id: &str| known.directory.channel(id).is_some_and(|c| matches!(c.kind, ChannelKind::Direct | ChannelKind::Group));
    if newly_linked {
        let recent = channels.into_iter().filter(|(id, _)| is_private(id)).take(CONVERSATIONS_AFTER_LINKING);
        return recent.map(|(id, _)| Fetch { channel: id.clone(), after: None }).collect();
    }
    let unread = channels.into_iter().filter_map(|(id, newest)| {
        let state = known.read_states.get(id).copied().unwrap_or_default();
        let wanted = *newest > state.read_up_to && (is_private(id) || state.mentions > 0);
        wanted.then(|| Fetch { channel: id.clone(), after: Some(state.read_up_to) })
    });
    unread.take(CONVERSATIONS_CAUGHT_UP).collect()
}

/// Fetches `channel`'s messages matching `query` and sends them in `update`, with the conversation.
fn fetch_into(helper: &Helper, channel: &str, query: &str, mut update: Event) -> Result<(), String> {
    let answer = helper.rest()?.get(&format!("/channels/{channel}/messages?{query}"))?;
    let mut known = helper.known();
    let muted = known.mutes.is_muted(&known.directory, channel, now());
    update.conversations.push(known.directory.conversation(channel, Some(muted)));
    for m in answer.as_array().map(Vec::as_slice).unwrap_or_default() {
        let read = known.is_read(channel, m["id"].as_str().unwrap_or_default());
        if let Some((messages, people)) = translate(m, &mut known.directory, read) {
            known.note_author(m["id"].as_str().unwrap_or_default(), m["author"]["id"].as_str().unwrap_or_default());
            update.messages.extend(messages);
            update.people.extend(people);
        }
    }
    drop(known);
    if !update.messages.is_empty() {
        helper.output.update(update);
    }
    Ok(())
}
