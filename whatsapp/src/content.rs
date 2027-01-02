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

fn media(kind: &'static str, text: &Option<String>, file_name: &Option<String>, mime: &Option<String>, only: wa::Message) -> Option<Content> {
    let [text, file_name, mime] = [text, file_name, mime].map(|s| s.clone().unwrap_or_default());
    Some(Content { kind, text, file_name, mime, media: only.encode_to_vec() })
}

/// A message holding only what `set` puts in it.
fn only(set: impl FnOnce(&mut wa::Message)) -> wa::Message {
    let mut only = wa::Message::default();
    set(&mut only);
    only
}

/// Reads what a message shows; None for one that shows nothing of its own, such as a reaction.
pub fn content_of(m: &wa::Message) -> Option<Content> {
    let none = &None;
    if let Some(t) = m.conversation.as_deref().filter(|t| !t.is_empty()) {
        return text("text", t);
    }
    if let Some(e) = m.extended_text_message.as_option() {
        return text("text", e.text.clone().unwrap_or_default());
    }
    if let Some(i) = m.image_message.as_option() {
        let packed = only(|p| p.image_message = m.image_message.clone());
        return media("image", &i.caption, none, &i.mimetype, packed);
    }
    if let Some(v) = m.video_message.as_option() {
        let packed = only(|p| p.video_message = m.video_message.clone());
        return media("video", &v.caption, none, &v.mimetype, packed);
    }
    if let Some(a) = m.audio_message.as_option() {
        let packed = only(|p| p.audio_message = m.audio_message.clone());
        return media("audio", none, none, &a.mimetype, packed);
    }
    if let Some(s) = m.sticker_message.as_option() {
        let packed = only(|p| p.sticker_message = m.sticker_message.clone());
        return media("sticker", none, none, &s.mimetype, packed);
    }
    if let Some(d) = m.document_message.as_option() {
        let packed = only(|p| p.document_message = m.document_message.clone());
        return media("document", &d.caption, &d.file_name, &d.mimetype, packed);
    }
    let or_empty = |s: &Option<String>| s.clone().unwrap_or_default();
    if let Some(l) = m.location_message.as_option() {
        return text("other", format!("Location: {} {}", or_empty(&l.name), or_empty(&l.address)));
    }
    if let Some(c) = m.contact_message.as_option() {
        return text("other", format!("Contact: {}", or_empty(&c.display_name)));
    }
    if let Some(p) = m.poll_creation_message.as_option().or(m.poll_creation_message_v3.as_option()) {
        return text("other", format!("Poll: {}", or_empty(&p.name)));
    }
    None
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
