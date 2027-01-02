//! Everything the helper keeps while it runs: the directory, the mutes, how far the user has read each channel, the
//! newest message in each, and who wrote the messages seen lately, for deletions, which do not say.

use std::collections::{HashMap, VecDeque};

use serde_json::Value;

use crate::directory::{text, user_name, Directory};
use crate::mutes::{entries, Mutes};

/// How many messages' authors are kept.
const AUTHORS_KEPT: usize = 5000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReadState {
    /// The newest message the user has read; 0 for none.
    pub read_up_to: u64,
    pub mentions: i64,
}

#[derive(Default)]
pub struct Known {
    pub directory: Directory,
    pub mutes: Mutes,
    pub read_states: HashMap<String, ReadState>,
    /// The newest message in each channel, as READY said.
    pub newest: HashMap<String, u64>,
    authors: HashMap<String, String>,
    author_order: VecDeque<String>,
}

pub fn id_number(id: &Value) -> u64 {
    id.as_str().and_then(|s| s.parse().ok()).unwrap_or(0)
}

impl Known {
    /// What READY says: the user, their private channels, their servers with the user's roles, their mutes and how far
    /// they have read. Both READY's older arrays and a newer client's objects of entries are read.
    pub fn from_ready(d: &Value) -> Known {
        let own = text(&d["user"]["id"]);
        let mut known = Known { directory: Directory::new(&own, &user_name(&d["user"])), ..Known::default() };
        for user in d["users"].as_array().into_iter().flatten() {
            known.directory.learn_user(user);
        }
        for channel in d["private_channels"].as_array().into_iter().flatten() {
            if let Some(id) = known.directory.learn_private_channel(channel) {
                known.newest.insert(id, id_number(&channel["last_message_id"]));
            }
        }
        let merged = d["merged_members"].as_array().map(Vec::as_slice).unwrap_or_default();
        for (index, guild) in d["guilds"].as_array().into_iter().flatten().enumerate() {
            let members = merged.get(index).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
            let roles = my_roles(members.iter().chain(guild["members"].as_array().into_iter().flatten()), &own);
            known.learn_guild(guild, roles);
        }
        for setting in entries(&d["user_guild_settings"]) {
            known.mutes.learn(setting);
        }
        for state in entries(&d["read_state"]) {
            let read = ReadState { read_up_to: id_number(&state["last_message_id"]), mentions: state["mention_count"].as_i64().unwrap_or(0) };
            known.read_states.insert(text(&state["id"]), read);
        }
        known
    }

    pub fn learn_guild(&mut self, guild: &Value, roles: Vec<String>) {
        self.directory.learn_guild(guild, roles);
        for channel in guild["channels"].as_array().into_iter().flatten() {
            self.newest.insert(text(&channel["id"]), id_number(&channel["last_message_id"]));
        }
    }

    pub fn note_author(&mut self, message: &str, author: &str) {
        if self.authors.insert(message.into(), author.into()).is_none() {
            self.author_order.push_back(message.into());
        }
        while self.author_order.len() > AUTHORS_KEPT {
            if let Some(oldest) = self.author_order.pop_front() {
                self.authors.remove(&oldest);
            }
        }
    }

    pub fn author_of(&self, message: &str) -> Option<&str> {
        self.authors.get(message).map(String::as_str)
    }

    /// Whether the user has read message `id` in `channel`, as far as Discord said.
    pub fn is_read(&self, channel: &str, id: &str) -> bool {
        let read_up_to = self.read_states.get(channel).map_or(0, |s| s.read_up_to);
        id.parse::<u64>().is_ok_and(|id| id <= read_up_to)
    }
}

/// The user's roles, from the member entries of a server.
pub fn my_roles<'a>(members: impl Iterator<Item = &'a Value>, own: &str) -> Vec<String> {
    let mut found = Vec::new();
    for member in members {
        let user = member["user_id"].as_str().or(member["user"]["id"].as_str());
        if user == Some(own) {
            found.extend(member["roles"].as_array().into_iter().flatten().filter_map(|r| r.as_str().map(String::from)));
        }
    }
    found
}
