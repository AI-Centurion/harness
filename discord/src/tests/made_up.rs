//! Made-up Discord data: the user Will Carter, a direct message with Lena, a group with Lena and Jonas, and the Tea Club
//! server, where Will has the Organisers role and has muted #announcements.

use serde_json::{json, Value};

pub const ME: &str = "100";
pub const LENA: &str = "200";
pub const JONAS: &str = "300";
pub const DIRECT: &str = "1001";
pub const GROUP: &str = "1002";
pub const SERVER: &str = "5000";
pub const GENERAL: &str = "5001";
pub const ANNOUNCEMENTS: &str = "5002";
pub const ORGANISERS: &str = "5100";

/// A message ID `n` steps after a fixed start, so that IDs sort in the order of `n`.
pub fn message_id(n: u64) -> String {
    (1_200_000_000_000_000_000u64 + n).to_string()
}

pub fn user(id: &str, username: &str, name: &str) -> Value {
    json!({ "id": id, "username": username, "global_name": name })
}

pub fn me() -> Value {
    user(ME, "will.carter", "Will Carter")
}

pub fn lena() -> Value {
    user(LENA, "lena.f", "Lena Fischer")
}

pub fn jonas() -> Value {
    user(JONAS, "jonasw", "")
}

/// READY as an older client gets it: arrays, with the recipients as users.
pub fn ready() -> Value {
    json!({
        "session_id": "made-up-session",
        "resume_gateway_url": "",
        "user": me(),
        "private_channels": [
            { "id": DIRECT, "type": 1, "recipients": [lena()], "last_message_id": message_id(10) },
            { "id": GROUP, "type": 3, "name": "Harbour Street", "recipients": [lena(), jonas()], "last_message_id": message_id(8) },
        ],
        "guilds": [{
            "id": SERVER,
            "name": "Tea Club",
            "roles": [{ "id": ORGANISERS, "name": "Organisers" }],
            "channels": [
                { "id": "5010", "type": 4, "name": "Chat" },
                { "id": GENERAL, "type": 0, "name": "general", "parent_id": "5010", "last_message_id": message_id(20) },
                { "id": ANNOUNCEMENTS, "type": 5, "name": "announcements", "last_message_id": message_id(3) },
            ],
        }],
        "merged_members": [[{ "user_id": ME, "roles": [ORGANISERS] }]],
        "user_guild_settings": { "entries": [
            { "guild_id": SERVER, "muted": false, "channel_overrides": [{ "channel_id": ANNOUNCEMENTS, "muted": true, "mute_config": null }] },
        ] },
        "read_state": { "entries": [
            { "id": DIRECT, "last_message_id": message_id(5), "mention_count": 0 },
            { "id": GROUP, "last_message_id": message_id(8), "mention_count": 0 },
            { "id": GENERAL, "last_message_id": message_id(15), "mention_count": 1 },
        ] },
    })
}

/// A message `n` in `channel` from `author`, with `content`.
pub fn message(n: u64, channel: &str, author: Value, content: &str) -> Value {
    let mut m = json!({ "id": message_id(n), "channel_id": channel, "type": 0, "author": author, "content": content, "mentions": [], "mention_roles": [], "attachments": [] });
    if channel.starts_with('5') {
        m["guild_id"] = SERVER.into();
    }
    m
}
