//! Made-up Telegram data: people, chats, messages and files, as Telegram's API shapes them.

use grammers_client::tl;

pub const MARIA: i64 = 111;
pub const ME: i64 = 999;
/// A basic group, a supergroup and a broadcast channel.
pub const FAMILY: i64 = 222;
pub const TEAM: i64 = 333;
pub const NEWS: i64 = 444;

pub fn to_user(id: i64) -> tl::enums::Peer {
    tl::enums::Peer::User(tl::types::PeerUser { user_id: id })
}

pub fn to_chat(id: i64) -> tl::enums::Peer {
    tl::enums::Peer::Chat(tl::types::PeerChat { chat_id: id })
}

pub fn to_channel(id: i64) -> tl::enums::Peer {
    tl::enums::Peer::Channel(tl::types::PeerChannel { channel_id: id })
}

pub fn user(id: i64, first_name: Option<&str>, username: Option<&str>, phone: Option<&str>) -> tl::enums::User {
    tl::enums::User::User(tl::types::User {
        is_self: id == ME, contact: false, mutual_contact: false, deleted: false, bot: false, bot_chat_history: false,
        bot_nochats: false, verified: false, restricted: false, min: false, bot_inline_geo: false, support: false,
        scam: false, apply_min_photo: false, fake: false, bot_attach_menu: false, premium: false,
        attach_menu_enabled: false, bot_can_edit: false, close_friend: false, stories_hidden: false,
        stories_unavailable: false, contact_require_premium: false, bot_business: false, bot_has_main_app: false,
        bot_forum_view: false, bot_forum_can_manage_topics: false, bot_can_manage_bots: false, bot_guestchat: false,
        bot_guard: false, bot_forum_sidebar: false, id, access_hash: Some(7), first_name: first_name.map(Into::into),
        last_name: None, username: username.map(Into::into), phone: phone.map(Into::into), photo: None, status: None,
        bot_info_version: None, restriction_reason: None, bot_inline_placeholder: None, lang_code: None,
        emoji_status: None, usernames: None, stories_max_id: None, color: None, profile_color: None,
        bot_active_users: None, bot_verification_icon: None, send_paid_messages_stars: None, linked_community_id: None,
    })
}

pub fn maria() -> tl::enums::User {
    user(MARIA, Some("Maria"), None, Some("4420"))
}

pub fn me() -> tl::enums::User {
    user(ME, Some("Sam"), None, Some("4410"))
}

pub fn basic_group(id: i64, title: &str) -> tl::enums::Chat {
    tl::enums::Chat::Chat(tl::types::Chat {
        creator: false, left: false, deactivated: false, call_active: false, call_not_empty: false, noforwards: false,
        id, title: title.into(), photo: tl::enums::ChatPhoto::Empty, participants_count: 3, date: 0, version: 0,
        migrated_to: None, admin_rights: None, default_banned_rights: None,
    })
}

/// A supergroup, or with `broadcast` a channel only its admins post in.
pub fn channel(id: i64, title: &str, broadcast: bool) -> tl::enums::Chat {
    tl::enums::Chat::Channel(tl::types::Channel {
        creator: false, left: false, broadcast, verified: false, megagroup: !broadcast, restricted: false,
        signatures: false, min: false, scam: false, has_link: false, has_geo: false, slowmode_enabled: false,
        call_active: false, call_not_empty: false, fake: false, gigagroup: false, noforwards: false, join_to_send: false,
        join_request: false, forum: false, stories_hidden: false, stories_hidden_min: false, stories_unavailable: false,
        signature_profiles: false, autotranslation: false, broadcast_messages_allowed: false, monoforum: false,
        forum_tabs: false, in_news: false, forum_sidebar: false, id, access_hash: Some(8), title: title.into(),
        username: None, photo: tl::enums::ChatPhoto::Empty, date: 0, restriction_reason: None, admin_rights: None,
        banned_rights: None, default_banned_rights: None, participants_count: None, usernames: None,
        stories_max_id: None, color: None, profile_color: None, emoji_status: None, level: None,
        subscription_until_date: None, bot_verification_icon: None, send_paid_messages_stars: None,
        linked_monoforum_id: None, linked_community_id: None, pinned_msg_id: None,
    })
}

/// Message `id` in `chat`, from `from` unless `out`, sent at `date`.
pub fn message(id: i32, chat: tl::enums::Peer, from: Option<tl::enums::Peer>, out: bool, text: &str) -> tl::types::Message {
    tl::types::Message {
        out, mentioned: false, media_unread: false, silent: false, post: false, from_scheduled: false, legacy: false,
        edit_hide: false, pinned: false, noforwards: false, invert_media: false, offline: false,
        video_processing_pending: false, paid_suggested_post_stars: false, paid_suggested_post_ton: false, id,
        from_id: from, from_boosts_applied: None, from_rank: None, peer_id: chat, saved_peer_id: None, fwd_from: None,
        via_bot_id: None, via_business_bot_id: None, guestchat_via_from: None, reply_to: None, date: 1_700_000_000 + id,
        message: text.into(), media: None, reply_markup: None, entities: None, views: None, forwards: None,
        replies: None, edit_date: None, post_author: None, grouped_id: None, reactions: None, restriction_reason: None,
        ttl_period: None, quick_reply_shortcut_id: None, effect: None, factcheck: None, report_delivery_until_date: None,
        paid_message_stars: None, suggested_post: None, schedule_repeat_period: None, summary_from_language: None,
        rich_message: None,
    }
}

pub fn photo() -> tl::enums::MessageMedia {
    let photo = Some(tl::enums::Photo::Empty(tl::types::PhotoEmpty { id: 5 }));
    tl::enums::MessageMedia::Photo(tl::types::MessageMediaPhoto { spoiler: false, live_photo: false, photo, ttl_seconds: None, video: None })
}

/// A file of type `mime` with these attributes; `voice` marks it a voice message.
pub fn file(mime: &str, attributes: Vec<tl::enums::DocumentAttribute>, voice: bool) -> tl::enums::MessageMedia {
    let document = tl::enums::Document::Document(tl::types::Document {
        id: 6, access_hash: 9, file_reference: Vec::new(), date: 0, mime_type: mime.into(), size: 4, thumbs: None,
        video_thumbs: None, dc_id: 2, attributes,
    });
    tl::enums::MessageMedia::Document(tl::types::MessageMediaDocument {
        nopremium: false, spoiler: false, video: false, round: false, voice, document: Some(document),
        alt_documents: None, video_cover: None, video_timestamp: None, ttl_seconds: None,
    })
}

pub fn file_named(name: &str) -> tl::enums::DocumentAttribute {
    tl::enums::DocumentAttribute::Filename(tl::types::DocumentAttributeFilename { file_name: name.into() })
}

pub fn with_media(mut m: tl::types::Message, media: tl::enums::MessageMedia) -> tl::types::Message {
    m.media = Some(media);
    m
}

pub fn settings(mute_until: Option<i32>) -> tl::enums::PeerNotifySettings {
    tl::enums::PeerNotifySettings::Settings(tl::types::PeerNotifySettings {
        show_previews: None, silent: None, mute_until, ios_sound: None, android_sound: None, other_sound: None,
        stories_muted: None, stories_hide_sender: None, stories_ios_sound: None, stories_android_sound: None,
        stories_other_sound: None,
    })
}

pub fn dialog(peer: tl::enums::Peer, top_message: i32, read_inbox_max_id: i32, mute_until: Option<i32>) -> tl::enums::Dialog {
    tl::enums::Dialog::Dialog(tl::types::Dialog {
        pinned: false, unread_mark: false, view_forum_as_messages: false, peer, top_message, read_inbox_max_id,
        read_outbox_max_id: 0, unread_count: 0, unread_mentions_count: 0, unread_reactions_count: 0,
        unread_poll_votes_count: 0, notify_settings: settings(mute_until), pts: None, draft: None, folder_id: None,
        ttl_period: None,
    })
}

pub fn new_message(m: tl::types::Message) -> tl::enums::Update {
    tl::enums::Update::NewMessage(tl::types::UpdateNewMessage { message: m.into(), pts: 1, pts_count: 1 })
}

pub fn new_channel_message(m: tl::types::Message) -> tl::enums::Update {
    tl::enums::Update::NewChannelMessage(tl::types::UpdateNewChannelMessage { message: m.into(), pts: 1, pts_count: 1 })
}
