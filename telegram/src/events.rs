//! What Telegram sends once signed in: new and edited messages, mutes, and reads made on another device.

use grammers_client::tl;

use crate::incoming::{add, add_edit};
use crate::names::{address, Directory};
use crate::protocol::{Event, Mute, ReadUpTo};

/// The update for Harness that `updates` make. `now`: seconds since 1970, for reads made elsewhere.
pub fn update_of(updates: &[tl::enums::Update], directory: &Directory, now: i64) -> Event {
    let mut event = Event::update();
    for update in updates {
        match update {
            tl::enums::Update::NewMessage(u) => add(&mut event, directory, &u.message, false),
            tl::enums::Update::NewChannelMessage(u) => add(&mut event, directory, &u.message, false),
            tl::enums::Update::EditMessage(u) => add_edit(&mut event, directory, &u.message),
            tl::enums::Update::EditChannelMessage(u) => add_edit(&mut event, directory, &u.message),
            tl::enums::Update::NotifySettings(u) => {
                if let tl::enums::NotifyPeer::Peer(p) = &u.peer {
                    event.mutes.push(Mute { conversation: address(&p.peer), muted: is_muted(&u.notify_settings, now) });
                }
            }
            // Telegram says up to which message, not when it was sent: once none is left unread, all are read.
            tl::enums::Update::ReadHistoryInbox(u) if u.still_unread_count == 0 => {
                event.read_up_to.push(ReadUpTo { conversation: address(&u.peer), at: now });
            }
            tl::enums::Update::ReadChannelInbox(u) if u.still_unread_count == 0 => {
                let channel = tl::enums::Peer::Channel(tl::types::PeerChannel { channel_id: u.channel_id });
                event.read_up_to.push(ReadUpTo { conversation: address(&channel), at: now });
            }
            _ => {}
        }
    }
    event
}

/// Whether a chat with these settings is muted at `now`.
pub fn is_muted(settings: &tl::enums::PeerNotifySettings, now: i64) -> bool {
    let tl::enums::PeerNotifySettings::Settings(s) = settings;
    s.mute_until.is_some_and(|until| i64::from(until) > now)
}
