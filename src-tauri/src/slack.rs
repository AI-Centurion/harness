//! Slack: signing in to one workspace as the user, with OAuth and PKCE (no client secret, so the client ID ships in
//! Harness). The browser goes to Slack's consent page; Slack sends it back to a listener on localhost (crate::oauth),
//! and the code it carries is traded for a user token (api.rs). The tokens go to the Keychain (crate::oauth); the
//! workspace's name, the user's and whether mentions are processed go to the settings table (store.rs).

mod agent;
mod agent_prompt;
mod api;
mod app_messages;
mod channel;
mod emoji;
mod files;
mod format;
mod forwarded;
mod ignore;
mod ignored_senders;
mod images;
mod locked;
mod message;
mod message_text;
mod oauth;
mod people;
mod poll;
mod post;
mod reactions;
mod read;
mod search;
mod store;
mod token;
mod triage;
mod triage_prompt;
mod voice;

pub use agent::{bring_in as bring_in_claude, end, send as send_to_slack, update as update_claude};
pub use emoji::custom as custom_emoji;
pub use ignore::sender_of_tab as ignore_sender_of_tab;
pub use ignored_senders::IgnoredSender;
pub use images::data_url as image_url;
pub use oauth::{cancel_sign_in, sign_in, sign_out};
pub use poll::{refresh as refresh_thread, start as start_polling};
pub use post::reply as post_reply;
pub use reactions::uses as reaction_uses;
pub use store::{edit_voice, set_mentions, set_reaction, status, stop_ignoring, voice, Status, Voice};
pub use voice::learn as learn_voice;

use crate::oauth::{callback::Redirect, keychain::Keychain};

/// The Harness Slack app's client ID. Not a secret: every sign-in link carries it.
const CLIENT_ID: &str = "92743494643.12943569636338";

/// The localhost ports registered as redirect URLs in the Slack app, tried in order until one is free.
const PORTS: [u16; 3] = [53682, 53683, 53684];

static REDIRECT: Redirect = Redirect { service: "Slack", activity: "sign-in", ports: &PORTS, path: "/slack" };

/// The Keychain service the tokens are saved under. A dev build keeps its sign-in in its own data folder, so it keeps
/// its tokens apart too: sharing them, its sign-in, sign-out or renewal would use up the installed app's.
const KEYCHAIN: Keychain = Keychain { item: if cfg!(debug_assertions) { "Harness Slack (dev)" } else { "Harness Slack" }, service: "Slack" };
const ACCESS: &str = "access";
const REFRESH: &str = "refresh";

/// The user scopes asked for: finding mentions and your messages (search), reading threads and the messages around a
/// mention (history), telling channels from DMs (read), names and your user groups, the messages you reacted to with
/// Harness's emoji (reactions:read), downloading the images in messages (files:read), sending text and images as you,
/// and the workspace's custom emoji, to show `:name:` as its image (emoji:read). Asked for now, so that features to come
/// need no further sign-in: reacting as you (reactions:write), people's profiles (users.profile:read), the workspace's
/// name and icon (team:read), and a channel's pinned messages and bookmarks (pins:read, bookmarks:read). No `admin.*`
/// or `identity.*` scope: those make the sign-in fail.
const USER_SCOPES: &str = "search:read,channels:history,groups:history,im:history,mpim:history,channels:read,groups:read,\
im:read,mpim:read,users:read,usergroups:read,reactions:read,chat:write,files:read,files:write,emoji:read,reactions:write,\
users.profile:read,team:read,pins:read,bookmarks:read";

/// The scopes added since the first sign-ins, which sign-ins from before they were asked for lack, so the tab asks the
/// user to sign in again (store.rs `Status`).
const NEEDED_SCOPES: [&str; 10] = [
    "reactions:read",
    "chat:write",
    "files:read",
    "files:write",
    "emoji:read",
    "reactions:write",
    "users.profile:read",
    "team:read",
    "pins:read",
    "bookmarks:read",
];

#[cfg(test)]
mod tests;
