//! Discord's own mutes: of a whole server, of a channel, of a channel's category, and of a direct or group message.
//! READY brings every setting, and USER_GUILD_SETTINGS_UPDATE one server's (or the private channels') again.

use std::collections::HashMap;

use serde_json::Value;

use crate::directory::{ChannelKind, Directory};
use crate::time::iso_seconds;

/// Muted, and until when in seconds since 1970; None for as long as the user keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Muted {
    on: bool,
    until: Option<i64>,
}

impl Muted {
    fn of(setting: &Value) -> Muted {
        Muted { on: setting["muted"].as_bool().unwrap_or(false), until: setting["mute_config"]["end_time"].as_str().and_then(iso_seconds) }
    }

    fn at(&self, now: i64) -> bool {
        self.on && self.until.is_none_or(|until| until > now)
    }
}

/// The key of the private channels' settings, which have no server.
const PRIVATE: &str = "";

#[derive(Default)]
pub struct Mutes {
    servers: HashMap<String, Muted>,
    channels: HashMap<String, Muted>,
}

/// The list in `settings`: an array, or the `entries` of a newer client's object.
pub fn entries(settings: &Value) -> &[Value] {
    settings.as_array().or(settings["entries"].as_array()).map(Vec::as_slice).unwrap_or_default()
}

impl Mutes {
    /// Takes one server's settings, or the private channels' when its guild_id is null. Gives the server, or "" for the
    /// private channels.
    pub fn learn(&mut self, setting: &Value) -> String {
        let server = setting["guild_id"].as_str().unwrap_or(PRIVATE).to_string();
        self.servers.insert(server.clone(), Muted::of(setting));
        for channel in setting["channel_overrides"].as_array().into_iter().flatten() {
            if let Some(id) = channel["channel_id"].as_str() {
                self.channels.insert(id.into(), Muted::of(channel));
            }
        }
        server
    }

    /// Whether Discord mutes `channel` at `now`: itself, its category or thread's channel, or its server.
    pub fn is_muted(&self, directory: &Directory, channel: &str, now: i64) -> bool {
        let muted = |map: &HashMap<String, Muted>, key: &str| map.get(key).is_some_and(|m| m.at(now));
        if muted(&self.channels, channel) {
            return true;
        }
        match directory.channel(channel).map(|c| &c.kind) {
            Some(ChannelKind::Server { guild, parent }) => {
                muted(&self.servers, guild) || parent.as_deref().is_some_and(|p| muted(&self.channels, p) || self.is_parent_category_muted(directory, p, now))
            }
            _ => false,
        }
    }

    /// Whether the category of a thread's channel is muted.
    fn is_parent_category_muted(&self, directory: &Directory, parent: &str, now: i64) -> bool {
        let Some(ChannelKind::Server { parent: Some(category), .. }) = directory.channel(parent).map(|c| &c.kind) else { return false };
        self.channels.get(category).is_some_and(|m| m.at(now))
    }

    /// The channels whose mute a change of `server`'s settings may have changed.
    pub fn channels_of(directory: &Directory, server: &str) -> Vec<String> {
        directory.channels_in(if server == PRIVATE { None } else { Some(server) })
    }
}
