//! Finding what calls on the user with `search.messages`: one search for `<@me>`, one per user group, and `to:me` for
//! direct and group messages. Search is loose, so each hit must also name the user or group (or be a direct message),
//! and the user's own messages are dropped.

use serde_json::Value;

use super::message::Me;
use super::{api, people};

/// A message that calls on the user, and the thread it belongs to.
#[derive(Debug, PartialEq, Clone)]
pub struct Hit {
    pub channel: String,
    pub channel_name: String,
    pub direct: bool,
    pub ts: String,
    /// The thread's first message: `ts` itself for a message outside a thread.
    pub thread_ts: String,
    /// Whether the message is in a thread, or starts one that has replies.
    pub in_thread: bool,
    pub permalink: String,
    /// The whole search hit, which `message::kept` reads.
    pub raw: Value,
}

/// The searches to run, each with the test a hit has to pass.
pub fn queries(me: &Me) -> Vec<(String, Test)> {
    let mut queries = vec![
        (format!("<@{}>", me.id), Test::Named),
        ("to:me".to_string(), Test::Direct),
    ];
    queries.extend(me.groups.iter().map(|g| (format!("<@{g}>"), Test::Named)));
    queries
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Test {
    /// The text names the user or one of their groups.
    Named,
    /// The message is in a direct or group message.
    Direct,
}

/// The newest hits for `query`, newest first, that pass `test` and are not the user's own.
pub fn run(token: &str, me: &Me, query: &str, test: Test) -> Result<Vec<Hit>, String> {
    let v = api::call(
        "search.messages",
        Some(token),
        &[
            ("query", query),
            ("sort", "timestamp"),
            ("sort_dir", "desc"),
            ("count", "40"),
        ],
    )?;
    Ok(hits(&v, me, test, &mut |user| people::name(token, user)))
}

/// The hits in a `search.messages` answer; `name` names the other person in a direct message.
pub fn hits(v: &Value, me: &Me, test: Test, name: &mut dyn FnMut(&str) -> String) -> Vec<Hit> {
    let matches = v["messages"]["matches"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    matches
        .iter()
        .filter_map(|m| hit(m, name))
        .filter(|h| passes(h, me, test))
        .collect()
}

fn passes(h: &Hit, me: &Me, test: Test) -> bool {
    api::text(&h.raw["user"]) != me.id
        && match test {
            Test::Named => me.is_named_in(&api::text(&h.raw["text"])),
            Test::Direct => h.direct,
        }
}

/// A search match as a hit, or None without a channel or ts; `name` names the other person in a direct message.
pub fn hit(m: &Value, name: &mut dyn FnMut(&str) -> String) -> Option<Hit> {
    let channel = &m["channel"];
    let (id, ts, permalink) = (
        api::text(&channel["id"]),
        api::text(&m["ts"]),
        api::text(&m["permalink"]),
    );
    if id.is_empty() || ts.is_empty() {
        return None;
    }
    let thread_ts = thread_of(&permalink);
    let direct = channel["is_im"] == true || channel["is_mpim"] == true;
    Some(Hit {
        channel_name: channel_name(channel, name),
        in_thread: thread_ts.is_some(),
        thread_ts: thread_ts.unwrap_or_else(|| ts.clone()),
        channel: id,
        direct,
        ts,
        permalink,
        raw: m.clone(),
    })
}

/// A search hit carries no thread, but its link does: `…/p1700000002000200?thread_ts=1700000001.000100&cid=C1`.
pub fn thread_of(permalink: &str) -> Option<String> {
    let query = permalink.split_once('?')?.1;
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix("thread_ts="))
        .filter(|ts| !ts.is_empty())
        .map(str::to_string)
}

/// `#general`, the other person for a direct message (`ann`), or everyone in a group message (`ann, bob`).
fn channel_name(channel: &Value, name: &mut dyn FnMut(&str) -> String) -> String {
    let slug = api::text(&channel["name"]);
    if channel["is_mpim"] == true {
        return group_members(&slug).join(", ");
    }
    if channel["is_im"] == true {
        return name(&other_person(channel));
    }
    format!("#{slug}")
}

/// A direct message's channel is named after the other person's ID; `user` holds it when the name does not.
fn other_person(channel: &Value) -> String {
    [&channel["user"], &channel["name"]]
        .into_iter()
        .map(api::text)
        .find(|u| !u.is_empty())
        .unwrap_or_default()
}

/// `mpdm-ann--bob--cy-1` as `[ann, bob, cy]`.
pub fn group_members(name: &str) -> Vec<&str> {
    let inner = name.strip_prefix("mpdm-").unwrap_or(name);
    let inner = inner.rsplit_once('-').map_or(inner, |(head, n)| {
        if n.chars().all(|c| c.is_ascii_digit()) {
            head
        } else {
            inner
        }
    });
    inner.split("--").collect()
}
