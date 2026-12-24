//! Direct messages from Slack apps, which `search.messages` leaves out of `to:me` (checked in December 2026): lists the
//! user's direct messages, keeps those with an app, and reads each one's new messages as the hits a search gives.
//!
//! What this asks of Slack is bounded, whatever the number of apps: at each poll, the app status of at most `LOOKUPS`
//! people (kept for as long as Harness runs) and the messages of at most `READS` apps, taking turns. The list is asked
//! for again every five minutes. All of it is well within the ten minutes `poll` looks back, so waiting a turn loses
//! no message.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::message::{self, Me};
use super::search::{self, Hit};
use super::{api, people};

const LIST_EVERY: Duration = Duration::from_secs(5 * 60);

/// `users.info` allows about 100 calls a minute.
const LOOKUPS: usize = 40;

/// `conversations.history` allows about 50 calls a minute, which the open tabs need too.
const READS: usize = 15;

/// A direct message's channel ID, and the person or app it is with.
#[derive(Clone, Debug, PartialEq)]
pub struct DirectMessage {
    pub channel: String,
    pub with: String,
}

/// `user`'s direct messages as last listed, and how many reads of apps' messages came before.
struct Listing {
    user: String,
    listed: Instant,
    direct_messages: Vec<DirectMessage>,
    reads: usize,
}

static LISTING: Mutex<Option<Listing>> = Mutex::new(None);

/// The messages apps sent the user after `oldest`, in the workspace at `workspace_url`. What Slack does not answer is
/// logged and left for a later poll.
pub fn new_hits(token: &str, me: &Me, workspace_url: &str, oldest: f64) -> Vec<Hit> {
    let mut listing = LISTING.lock().unwrap_or_else(|e| e.into_inner());
    refresh(&mut listing, token, me);
    let Some(listing) = listing.as_mut() else { return Vec::new() };
    let apps = with_apps(token, &listing.direct_messages);
    let turn = next_turn(&apps, listing.reads);
    listing.reads += turn.len();
    let mut found = Vec::new();
    for app in turn {
        match api::call("conversations.history", Some(token), &[("channel", &app.channel), ("oldest", &format!("{oldest:.6}")), ("limit", "100")]) {
            Ok(v) => found.extend(hits(&v, &app, me, workspace_url, &mut |user| people::name(token, user))),
            Err(e) => eprintln!("Slack: the messages from the app {}: {e}", app.with),
        }
    }
    found
}

/// Lists the direct messages again when the list is old or another user's. When that fails, the user's old list stays.
fn refresh(listing: &mut Option<Listing>, token: &str, me: &Me) {
    if listing.as_ref().is_some_and(|l| l.user != me.id) {
        *listing = None;
    }
    if listing.as_ref().is_some_and(|l| l.listed.elapsed() < LIST_EVERY) {
        return;
    }
    match list(token) {
        Ok(direct_messages) => {
            let reads = listing.as_ref().map_or(0, |l| l.reads);
            *listing = Some(Listing { user: me.id.clone(), listed: Instant::now(), direct_messages, reads });
        }
        Err(e) => eprintln!("Slack: the list of direct messages: {e}"),
    }
}

fn list(token: &str) -> Result<Vec<DirectMessage>, String> {
    let (mut found, mut cursor) = (Vec::new(), String::new());
    loop {
        let v = api::call("users.conversations", Some(token), &[("types", "im"), ("limit", "200"), ("cursor", &cursor)])?;
        found.extend(direct_messages(&v));
        cursor = api::text(&v["response_metadata"]["next_cursor"]);
        if cursor.is_empty() {
            return Ok(found);
        }
    }
}

/// The direct messages in a `users.conversations` answer, without those with a deleted account.
pub fn direct_messages(v: &Value) -> Vec<DirectMessage> {
    let channels = v["channels"].as_array().map(Vec::as_slice).unwrap_or_default();
    let open = channels.iter().filter(|c| c["is_user_deleted"] != true);
    open.map(|c| DirectMessage { channel: api::text(&c["id"]), with: api::text(&c["user"]) }).filter(|d| !d.channel.is_empty() && !d.with.is_empty()).collect()
}

/// Those of `direct_messages` known to be with an app, after looking up at most `LOOKUPS` of the others.
fn with_apps(token: &str, direct_messages: &[DirectMessage]) -> Vec<DirectMessage> {
    for unknown in direct_messages.iter().filter(|d| people::known_app(&d.with).is_none()).take(LOOKUPS) {
        people::look_up_app(token, &unknown.with);
    }
    direct_messages.iter().filter(|d| people::known_app(&d.with) == Some(true)).cloned().collect()
}

/// The at most `READS` of `apps` to read next, after `reads` earlier reads.
pub fn next_turn(apps: &[DirectMessage], reads: usize) -> Vec<DirectMessage> {
    let start = reads.checked_rem(apps.len()).unwrap_or(0);
    apps.iter().cycle().skip(start).take(apps.len().min(READS)).cloned().collect()
}

/// The messages in a `conversations.history` answer for `app` that Harness keeps and that are not the user's own.
pub fn hits(v: &Value, app: &DirectMessage, me: &Me, workspace_url: &str, name: &mut dyn FnMut(&str) -> String) -> Vec<Hit> {
    let messages = v["messages"].as_array().map(Vec::as_slice).unwrap_or_default();
    let from_app = messages.iter().filter(|m| api::text(&m["user"]) != me.id);
    let mut found = Vec::new();
    for m in from_app {
        if message::kept(m, name, &mut |_| None, me, true).is_some() {
            found.extend(search::hit(&as_match(m, app, workspace_url), name));
        }
    }
    found
}

/// `m` with the channel and link a search match carries.
fn as_match(m: &Value, app: &DirectMessage, workspace_url: &str) -> Value {
    let mut found = m.clone();
    found["channel"] = json!({ "id": app.channel, "is_im": true, "user": app.with });
    found["permalink"] = json!(permalink(m, &app.channel, workspace_url));
    found
}

/// The link `chat.getPermalink` gives for `m`, which names its thread when it has one.
fn permalink(m: &Value, channel: &str, workspace_url: &str) -> String {
    let (ts, thread_ts) = (api::text(&m["ts"]), api::text(&m["thread_ts"]));
    let link = format!("{}/archives/{channel}/p{}", workspace_url.trim_end_matches('/'), ts.replace('.', ""));
    if thread_ts.is_empty() { link } else { format!("{link}?thread_ts={thread_ts}&cid={channel}") }
}
