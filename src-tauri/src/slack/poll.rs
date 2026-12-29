//! Every 45 seconds while signed in with mentions on: searches for what calls on the user, reads the direct messages
//! apps sent them and lists the messages they reacted to with Harness's emoji, opens a tab for each new conversation
//! (or adds to the one it belongs to), reads the newer messages of every open tab and Slack's marker of how far the user
//! has read it (read_marker.rs), and triages new tabs. A tab whose
//! reply box has focus is also caught up on its own every few seconds (`refresh`), between these polls.
//!
//! Only mentions newer than when mentions were first polled count, less ten minutes, since search can lag behind;
//! a mention any tab already holds is skipped, so a tab the user ended opens again only for a new mention. A reacted
//! message counts whatever its age, once: it is noted as handled when it is in its tab. A mention from a muted
//! sender (`muted_senders`) opens no tab, but one they react to still does.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

use super::message::{self, Me};
use super::reactions::{self, Reacted};
use super::search::{self, Hit};
use super::read::Newer;
use super::{app_messages, muted_senders, people, read, read_marker, store, token, triage};
use crate::db::{self, NewSlackThread, SlackThread};
use crate::{with_db, Db};

const EVERY: Duration = Duration::from_secs(45);

/// Seconds before the newest message seen that a search still looks at, for messages search found late.
const OVERLAP: f64 = 600.0;

/// The settings key of the newest message seen, as a Slack ts.
const SEEN_KEY: &str = "slack_seen_ts";

pub fn start(app: AppHandle) {
    std::thread::spawn(move || loop {
        if let Err(e) = once(&app) {
            eprintln!("Slack: {e}");
        }
        std::thread::sleep(EVERY);
    });
}

fn once(app: &AppHandle) -> Result<(), String> {
    let db = app.state::<Db>();
    let status = with_db(&db, store::status)?;
    let (Some(workspace), true) = (status.workspace, status.mentions) else { return Ok(()) };
    let token = token::access(&db)?;
    let me = me(&token, workspace.user_id)?;
    let Some(seen) = with_db(&db, |c| db::get_setting(c, SEEN_KEY))? else {
        // The first poll: only what comes from now on.
        return with_db(&db, |c| db::set_setting(c, SEEN_KEY, &format!("{}.000000", token::now())));
    };
    let hits = new_hits(&token, &me, &workspace.url, &seen)?;
    for hit in hits.iter().filter(|h| !muted_senders::sent_by_any(h, &status.muted_senders)) {
        take(&db, &token, &me, hit)?;
    }
    if let Some(newest) = hits.iter().map(|h| h.ts.as_str()).max().filter(|ts| *ts > seen.as_str()) {
        with_db(&db, |c| db::set_setting(c, SEEN_KEY, newest))?;
    }
    take_reacted(&db, &token, &me, &status.reaction)?;
    let threads = with_db(&db, db::open_slack_threads)?;
    let markers = read_marker::channel_markers(&token, &with_db(&db, |c| channels_wanting_markers(c, &threads))?);
    for thread in &threads {
        catch_up(&db, &token, &me, thread, &markers)?;
    }
    triage::pending(app, &token)
}

/// The signed-in user with their user groups as last fetched, so catching up one tab, which the reply box asks for every
/// few seconds, does not list the workspace's user groups each time. Every poll fetches them again.
pub(super) static LAST_ME: Mutex<Option<Me>> = Mutex::new(None);

/// The signed-in user `id` with the user groups they are in, fetched now.
fn me(token: &str, id: String) -> Result<Me, String> {
    let me = Me { groups: people::groups(token, &id)?, id };
    *LAST_ME.lock().unwrap_or_else(PoisonError::into_inner) = Some(me.clone());
    Ok(me)
}

/// The signed-in user `id` with their user groups as last fetched, or fetched now when none were for that user.
pub(super) fn last_me(token: &str, id: String) -> Result<Me, String> {
    let last = LAST_ME.lock().unwrap_or_else(PoisonError::into_inner).clone().filter(|me| me.id == id);
    last.map_or_else(|| me(token, id), Ok)
}

/// Saves what the tab `id` gained since its newest saved message; the reply box asks for this every few seconds while
/// it has focus, so replies in the conversation show before the next poll.
pub fn refresh(db: &Db, id: i64) -> Result<(), String> {
    let thread = with_db(db, |c| db::slack_thread(c, id))?;
    catch_up_now(db, &token::access(db)?, &thread)
}

/// Saves what `thread` gained since its newest saved message now rather than at the next poll, so a reply the user just
/// posted shows at once. Messages are saved once per (thread, ts), so the next poll does not add the reply again.
pub fn catch_up_now(db: &Db, token: &str, thread: &SlackThread) -> Result<(), String> {
    let Some(workspace) = with_db(db, store::status)?.workspace else { return Ok(()) };
    catch_up(db, token, &last_me(token, workspace.user_id)?, thread, &HashMap::new())
}

/// The channels whose marker the tabs in `threads` take (read_marker.rs `wants_channel_marker`).
pub(super) fn channels_wanting_markers(c: &Connection, threads: &[SlackThread]) -> Result<Vec<String>, String> {
    let mut channels = Vec::new();
    for t in threads {
        if read_marker::wants_channel_marker(t, follows_conversation(c, t)?) {
            channels.push(t.channel.clone());
        }
    }
    Ok(channels)
}

/// Every search's hits and the direct messages from apps since `seen`, less the overlap, oldest first, each once.
fn new_hits(token: &str, me: &Me, workspace_url: &str, seen: &str) -> Result<Vec<Hit>, String> {
    let mut hits = Vec::new();
    for (query, test) in search::queries(me) {
        hits.extend(search::run(token, me, &query, test)?);
    }
    hits.extend(app_messages::new_hits(token, me, workspace_url, floor(seen)));
    Ok(since(hits, seen))
}

/// The ts after which messages still count when the newest seen is `seen`.
fn floor(seen: &str) -> f64 {
    seen.parse::<f64>().unwrap_or(0.0) - OVERLAP
}

pub fn since(mut hits: Vec<Hit>, seen: &str) -> Vec<Hit> {
    let floor = floor(seen);
    hits.retain(|h| h.ts.parse::<f64>().is_ok_and(|ts| ts > floor));
    hits.sort_by(|a, b| a.ts.cmp(&b.ts));
    hits.dedup_by(|a, b| a.channel == b.channel && a.ts == b.ts);
    hits
}

/// Puts `hit` in its tab, opened again if ended: the tab of its thread; else for a message outside a thread, a direct
/// message's main tab or the channel's tab that follows the channel; else a new tab.
fn take(db: &Db, token: &str, me: &Me, hit: &Hit) -> Result<(), String> {
    if with_db(db, |c| db::slack_message_seen(c, &hit.channel, &hit.ts))? {
        return Ok(());
    }
    route(db, token, me, hit)
}

/// Puts each message the user reacted to with `emoji` and that is not handled yet in its tab, as `take` does, even
/// when a tab already holds it, and notes it handled. One that fails is tried again at the next check.
fn take_reacted(db: &Db, token: &str, me: &Me, emoji: &str) -> Result<(), String> {
    let mut is_new = |r: &Reacted| with_db(db, |c| db::slack_reaction_handled(c, &r.channel, &r.ts)).map(|handled| !handled);
    for reacted in reactions::list(token, &me.id, emoji, &mut is_new)? {
        let routed = reactions::hit(token, &reacted).and_then(|hit| route(db, token, me, &hit));
        match routed {
            Ok(()) => with_db(db, |c| db::mark_slack_reaction_handled(c, &reacted.channel, &reacted.ts))?,
            Err(e) => eprintln!("Slack: the message reacted to at {} in {}: {e}", reacted.ts, reacted.channel),
        }
    }
    Ok(())
}

/// Puts `hit` in the tab `take` describes.
fn route(db: &Db, token: &str, me: &Me, hit: &Hit) -> Result<(), String> {
    match with_db(db, |c| find_tab(c, hit))? {
        Some(thread) => add_to(db, token, me, &thread, hit),
        None => open(db, token, me, hit),
    }
}

/// The tab `hit` belongs in, if it has one.
pub(super) fn find_tab(c: &Connection, hit: &Hit) -> Result<Option<SlackThread>, String> {
    if hit.direct && hit.in_thread {
        return db::direct_thread_slack_thread(c, &hit.channel, &hit.thread_ts);
    }
    if hit.direct {
        return db::direct_slack_thread(c, &hit.channel);
    }
    let existing = db::find_slack_thread(c, &hit.channel, &hit.thread_ts)?;
    if existing.is_some() || hit.in_thread {
        return Ok(existing);
    }
    db::channel_slack_thread(c, &hit.channel)
}

/// Opens `thread` if ended, brings it up to date, and adds `hit`, which a channel's history leaves out when it is a
/// thread reply; the tab then holds thread replies, unless it is the thread's own.
pub(super) fn add_to(db: &Db, token: &str, me: &Me, thread: &SlackThread, hit: &Hit) -> Result<(), String> {
    with_db(db, |c| db::reopen_slack_thread(c, thread.id))?;
    catch_up(db, token, me, thread, &HashMap::new())?;
    if hit.in_thread && !thread.in_thread {
        with_db(db, |c| db::set_slack_thread_replies(c, thread.id))?;
    }
    let found = message::read(&hit.raw, token, me, hit.direct);
    with_db(db, |c| db::add_slack_messages(c, thread.id, &me.id, found.as_slice())).map(|_| ())
}

fn open(db: &Db, token: &str, me: &Me, hit: &Hit) -> Result<(), String> {
    let messages = read::first(token, me, hit)?;
    let new = NewSlackThread {
        channel: &hit.channel,
        channel_name: &hit.channel_name,
        thread_ts: &hit.thread_ts,
        in_thread: hit.in_thread,
        direct: hit.direct,
        permalink: &hit.permalink,
    };
    with_db(db, |c| {
        let id = db::add_slack_thread(c, &new)?;
        db::add_slack_messages(c, id, &me.id, &messages).map(|_| ())
    })
}

/// Saves the messages `thread` gained since its newest saved one, Slack's marker of how far the user has read it,
/// from its thread's answer or `channel_markers`, and the forwarded messages it is missing.
pub(super) fn catch_up(db: &Db, token: &str, me: &Me, thread: &SlackThread, channel_markers: &HashMap<String, String>) -> Result<(), String> {
    let after = with_db(db, |c| db::latest_slack_ts(c, thread.id))?.unwrap_or_else(|| thread.thread_ts.clone());
    let follows = with_db(db, |c| follows_conversation(c, thread))?;
    let newer = read::newer(token, me, thread, &after, follows)?;
    with_db(db, |c| db::add_slack_messages(c, thread.id, &me.id, &newer.messages))?;
    if let Err(e) = with_db(db, |c| keep_marker(c, &me.id, thread, follows, &newer, channel_markers)) {
        eprintln!("Slack: the read marker of {}: {e}", thread.channel_name);
    }
    if with_db(db, |c| db::slack_forwards_missing(c, thread.id))? {
        // Tried again at the next check; the thread is up to date either way.
        if let Err(e) = add_missing_forwards(db, token, me, thread, follows) {
            eprintln!("Slack: the forwarded messages of {}: {e}", thread.channel_name);
        }
    }
    Ok(())
}

/// Saves the marker `read_marker::tab_marker` picks for `thread`, after noting the thread replies `newer` shows it
/// holds; a tab Slack gave no marker for keeps the one it had. A thread whose replies were just noted needs no
/// fresh copy of the tab: `tab_marker` gives a tab with thread replies no channel marker either way.
pub(super) fn keep_marker(c: &Connection, me: &str, thread: &SlackThread, follows: bool, newer: &Newer, channel_markers: &HashMap<String, String>) -> Result<(), String> {
    if !thread.in_thread && !thread.holds_thread_replies && newer.thread.as_ref().is_some_and(|t| t.has_replies) {
        db::set_slack_thread_replies(c, thread.id)?;
    }
    match read_marker::tab_marker(thread, follows, newer.thread.as_ref(), channel_markers) {
        Some(ts) => db::set_slack_read_marker(c, thread.id, &ts, me),
        None => Ok(()),
    }
}

/// Reads `thread`, saved before Harness kept forwarded messages, once more for those among its messages.
fn add_missing_forwards(db: &Db, token: &str, me: &Me, thread: &SlackThread, follows: bool) -> Result<(), String> {
    let (first, last) = with_db(db, |c| Ok((db::earliest_slack_ts(c, thread.id)?, db::latest_slack_ts(c, thread.id)?)))?;
    let saved = first.zip(last).filter(|_| follows);
    let messages = read::forwards(token, me, thread, saved.as_ref().map(|(first, last)| (first.as_str(), last.as_str())))?;
    with_db(db, |c| db::add_missing_slack_forwards(c, thread.id, &messages))
}

/// Whether `thread` follows its whole conversation: it is its direct message's main tab, or its replies go to the
/// channel. A direct message's thread tabs, and its later tabs from before it had a main one, keep to their thread.
pub(super) fn follows_conversation(c: &Connection, thread: &SlackThread) -> Result<bool, String> {
    if thread.direct {
        return Ok(db::direct_slack_thread(c, &thread.channel)?.is_some_and(|t| t.id == thread.id));
    }
    Ok(thread.reply_to == db::REPLY_CHANNEL)
}
