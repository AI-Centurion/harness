//! What the helper knows of the account: the user, the channels it can read, the servers they are in with the user's
//! roles there, and people's names. Filled from the gateway's READY and kept up to date by its later events.

use std::collections::HashMap;

use serde_json::Value;

use crate::protocol::{Conversation, Person};

#[derive(Clone, Debug, PartialEq)]
pub enum ChannelKind {
    Direct,
    Group,
    /// A channel or thread in a server. `parent`: a channel's category, or a thread's channel.
    Server { guild: String, parent: Option<String> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub kind: ChannelKind,
    /// A server channel's or thread's own name, a group's name, or the other person's name.
    pub name: String,
}

#[derive(Default, Clone, Debug)]
pub struct Guild {
    pub name: String,
    /// The roles the user has there.
    pub my_roles: Vec<String>,
    pub role_names: HashMap<String, String>,
}

#[derive(Default)]
pub struct Directory {
    /// The user's ID.
    pub own: String,
    pub own_name: String,
    channels: HashMap<String, Channel>,
    guilds: HashMap<String, Guild>,
    people: HashMap<String, String>,
}

/// A user's name: the display name they chose, else their username.
pub fn user_name(user: &Value) -> String {
    let given = user["global_name"].as_str().filter(|n| !n.is_empty());
    given.or(user["username"].as_str()).unwrap_or("Unknown person").to_string()
}

pub fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

impl Directory {
    pub fn new(own: &str, own_name: &str) -> Directory {
        Directory { own: own.into(), own_name: own_name.into(), ..Directory::default() }
    }

    /// Learns a user's name, and gives it as a person for Harness.
    pub fn learn_user(&mut self, user: &Value) -> Option<Person> {
        let id = user["id"].as_str()?;
        let name = user_name(user);
        self.people.insert(id.into(), name.clone());
        Some(Person { address: id.into(), name, placeholder: false })
    }

    pub fn person_name(&self, id: &str) -> Option<&str> {
        self.people.get(id).map(String::as_str)
    }

    /// Learns a direct or group message channel. Its recipients are users, or IDs of users learnt before.
    pub fn learn_private_channel(&mut self, c: &Value) -> Option<String> {
        let id = c["id"].as_str()?.to_string();
        let recipients: Vec<String> = match c["recipients"].as_array() {
            Some(users) => users.iter().filter_map(|u| self.learn_user(u).map(|p| p.name)).collect(),
            None => c["recipient_ids"].as_array().into_iter().flatten().filter_map(|id| self.person_name(id.as_str()?).map(String::from)).collect(),
        };
        let kind = if c["type"].as_i64() == Some(3) { ChannelKind::Group } else { ChannelKind::Direct };
        let given = c["name"].as_str().filter(|n| !n.is_empty());
        let name = given.map(String::from).unwrap_or_else(|| recipients.join(", "));
        self.channels.insert(id.clone(), Channel { kind, name });
        Some(id)
    }

    /// Learns a server's name, its channels, threads and roles, and the user's roles in it, from `guild`.
    pub fn learn_guild(&mut self, guild: &Value, my_roles: Vec<String>) {
        let Some(id) = guild["id"].as_str() else { return };
        let name = guild["name"].as_str().or(guild["properties"]["name"].as_str()).unwrap_or_default().to_string();
        let role_names = guild["roles"].as_array().into_iter().flatten().filter_map(|r| Some((text(&r["id"]), r["name"].as_str()?.to_string()))).collect();
        self.guilds.insert(id.into(), Guild { name, my_roles, role_names });
        for channel in guild["channels"].as_array().into_iter().flatten().chain(guild["threads"].as_array().into_iter().flatten()) {
            self.learn_server_channel(channel, id);
        }
    }

    /// Learns a server channel or thread in `guild`.
    pub fn learn_server_channel(&mut self, c: &Value, guild: &str) {
        let Some(id) = c["id"].as_str() else { return };
        let parent = c["parent_id"].as_str().map(String::from);
        let kind = ChannelKind::Server { guild: guild.into(), parent };
        self.channels.insert(id.into(), Channel { kind, name: text(&c["name"]) });
    }

    /// Learns a channel from a CHANNEL_CREATE, CHANNEL_UPDATE or THREAD_CREATE, whichever kind it is.
    pub fn learn_channel(&mut self, c: &Value) {
        match c["guild_id"].as_str() {
            Some(guild) => self.learn_server_channel(c, guild),
            None => drop(self.learn_private_channel(c)),
        }
    }

    pub fn channel(&self, id: &str) -> Option<&Channel> {
        self.channels.get(id)
    }

    pub fn set_my_roles(&mut self, guild: &str, roles: Vec<String>) {
        self.guilds.entry(guild.into()).or_default().my_roles = roles;
    }

    /// The server channels of `guild`, or the private channels when it is None.
    pub fn channels_in(&self, guild: Option<&str>) -> Vec<String> {
        let inside = |c: &Channel| match (&c.kind, guild) {
            (ChannelKind::Server { guild: g, .. }, Some(wanted)) => g == wanted,
            (ChannelKind::Direct | ChannelKind::Group, None) => true,
            _ => false,
        };
        self.channels.iter().filter(|(_, c)| inside(c)).map(|(id, _)| id.clone()).collect()
    }

    /// Whether a message with these mentions, in `channel`, calls on the user: every message in a direct or group
    /// message, and in a server one that names the user or one of their roles. @everyone and @here do not count.
    pub fn calls_on_me(&self, channel: &str, mentions: &Value, mention_roles: &Value) -> bool {
        let Some(ChannelKind::Server { guild, .. }) = self.channel(channel).map(|c| &c.kind) else { return true };
        let named = mentions.as_array().into_iter().flatten().any(|u| u["id"].as_str() == Some(self.own.as_str()));
        let my_roles = self.guilds.get(guild).map(|g| g.my_roles.as_slice()).unwrap_or_default();
        named || mention_roles.as_array().into_iter().flatten().any(|r| r.as_str().is_some_and(|r| my_roles.iter().any(|m| m == r)))
    }

    /// The channel as a conversation for Harness: a direct message named after the other person, a group, or a server
    /// channel named with its server.
    pub fn conversation(&self, id: &str, muted: Option<bool>) -> Conversation {
        let (name, group) = match self.channel(id) {
            None => (String::new(), true),
            Some(Channel { kind: ChannelKind::Direct, name }) => (name.clone(), false),
            Some(Channel { kind: ChannelKind::Group, name }) => (name.clone(), true),
            Some(Channel { kind: ChannelKind::Server { guild, .. }, name }) => {
                let server = self.guilds.get(guild).map(|g| g.name.as_str()).unwrap_or_default();
                (if server.is_empty() { format!("#{name}") } else { format!("#{name} · {server}") }, true)
            }
        };
        Conversation { address: id.into(), name, group, muted }
    }

    /// A channel's name as `<#id>` shows it.
    pub fn channel_name(&self, id: &str) -> Option<&str> {
        self.channels.get(id).map(|c| c.name.as_str())
    }

    /// A role's name, in whichever server has it.
    pub fn role_name(&self, id: &str) -> Option<&str> {
        self.guilds.values().find_map(|g| g.role_names.get(id)).map(String::as_str)
    }
}
