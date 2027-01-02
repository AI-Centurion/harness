//! What a message shows: its kind, text and file, and the media part needed to download the file later.

use ct_codecs::{Base64, Decoder, Encoder};
use serde::{Deserialize, Serialize};
use whatsapp_rust::waproto::prelude::ProtoMessage;
use whatsapp_rust::waproto::whatsapp as wa;
use wa::message::protocol_message::Type as ChangeType;

use crate::protocol::Edit;

#[derive(Debug, Default, PartialEq)]
pub struct Content {
    pub kind: &'static str,
    pub text: String,
    pub file_name: String,
    pub mime: String,
    /// A message holding only the media part, packed as protobuf; empty for a message with no file.
    pub media: Vec<u8>,
}

fn text(kind: &'static str, text: impl Into<String>) -> Option<Content> {
    Some(Content { kind, text: text.into(), ..Content::default() })
}

fn or_empty(s: &Option<String>) -> String {
    s.clone().unwrap_or_default()
}

/// A message holding only the media part `set` puts in it, packed as protobuf.
fn media_part(set: impl FnOnce(&mut wa::Message)) -> Vec<u8> {
    let mut only = wa::Message::default();
    set(&mut only);
    only.encode_to_vec()
}

/// Reads what a message shows; None for one that shows nothing of its own, such as a reaction.
pub fn content_of(m: &wa::Message) -> Option<Content> {
    text_of(m).or_else(|| file_of(m)).or_else(|| other_of(m))
}

fn text_of(m: &wa::Message) -> Option<Content> {
    if let Some(t) = m.conversation.as_deref().filter(|t| !t.is_empty()) {
        return text("text", t);
    }
    text("text", or_empty(&m.extended_text_message.as_option()?.text))
}

/// A photo, video, voice message, sticker or document.
fn file_of(m: &wa::Message) -> Option<Content> {
    if let Some(i) = m.image_message.as_option() {
        let media = media_part(|p| p.image_message = m.image_message.clone());
        return Some(Content { kind: "image", text: or_empty(&i.caption), mime: or_empty(&i.mimetype), media, ..Content::default() });
    }
    if let Some(v) = m.video_message.as_option() {
        let media = media_part(|p| p.video_message = m.video_message.clone());
        return Some(Content { kind: "video", text: or_empty(&v.caption), mime: or_empty(&v.mimetype), media, ..Content::default() });
    }
    if let Some(a) = m.audio_message.as_option() {
        let media = media_part(|p| p.audio_message = m.audio_message.clone());
        return Some(Content { kind: "audio", mime: or_empty(&a.mimetype), media, ..Content::default() });
    }
    if let Some(s) = m.sticker_message.as_option() {
        let media = media_part(|p| p.sticker_message = m.sticker_message.clone());
        return Some(Content { kind: "sticker", mime: or_empty(&s.mimetype), media, ..Content::default() });
    }
    let d = m.document_message.as_option()?;
    let media = media_part(|p| p.document_message = m.document_message.clone());
    Some(Content { kind: "document", text: or_empty(&d.caption), file_name: or_empty(&d.file_name), mime: or_empty(&d.mimetype), media })
}

/// A location, contact card or poll, shown as a line of text.
fn other_of(m: &wa::Message) -> Option<Content> {
    if let Some(l) = m.location_message.as_option() {
        return text("other", format!("Location: {} {}", or_empty(&l.name), or_empty(&l.address)));
    }
    if let Some(c) = m.contact_message.as_option() {
        return text("other", format!("Contact: {}", or_empty(&c.display_name)));
    }
    let poll = m.poll_creation_message.as_option().or(m.poll_creation_message_v3.as_option())?;
    text("other", format!("Poll: {}", or_empty(&poll.name)))
}

/// The edit or deletion a protocol message makes; None for the other kinds of protocol message.
pub fn edit_of(change: &wa::message::ProtocolMessage, conversation: &str, sender: &str, from_me: bool) -> Option<Edit> {
    let id = change.key.as_option().and_then(|k| k.id.clone()).unwrap_or_default();
    let edit = Edit { conversation: conversation.into(), id, sender: sender.into(), from_me, ..Edit::default() };
    match change.r#type {
        Some(ChangeType::REVOKE) => Some(Edit { deleted: true, ..edit }),
        Some(ChangeType::MESSAGE_EDIT) => {
            let content = content_of(change.edited_message.as_option()?)?;
            Some(Edit { text: content.text, ..edit })
        }
        _ => None,
    }
}

/// The addresses exactly as WhatsApp gave them, and the message's media part: what the Go helper wrote, so the
/// messages it saved can still be marked read and downloaded.
#[derive(Serialize, Deserialize, Debug, Default, PartialEq)]
pub struct ServiceData {
    pub chat: String,
    pub sender: String,
    /// Base64, as Go writes bytes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    media: String,
}

impl ServiceData {
    pub fn new(chat: String, sender: String, media: &[u8]) -> ServiceData {
        let media = Base64::encode_to_string(media).unwrap_or_default();
        ServiceData { chat, sender, media }
    }

    pub fn write(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn read(text: &str) -> Result<ServiceData, String> {
        serde_json::from_str(text).map_err(|e| format!("unreadable service data: {e}"))
    }

    /// The message holding only the media part.
    pub fn media(&self) -> Result<wa::Message, String> {
        let packed = Base64::decode_to_vec(&self.media, None).map_err(|e| format!("unreadable media part: {e}"))?;
        wa::Message::decode_from_slice(&packed).map_err(|e| format!("unreadable media part: {e}"))
    }
}
