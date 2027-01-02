use ct_codecs::{Base64, Encoder};
use whatsapp_rust::waproto::prelude::{MessageField, ProtoMessage};
use whatsapp_rust::waproto::whatsapp as wa;
use wa::message::protocol_message::Type as ChangeType;

use crate::content::{content_of, edit_of, ServiceData};
use crate::protocol::Edit;

fn text_message(text: &str) -> wa::Message {
    let mut m = wa::Message::default();
    m.conversation = Some(text.into());
    m
}

fn photo(caption: &str) -> wa::Message {
    let mut image = wa::message::ImageMessage::default();
    image.caption = Some(caption.into());
    image.mimetype = Some("image/jpeg".into());
    let mut m = wa::Message::default();
    m.image_message = MessageField::some(image);
    m
}

#[test]
fn a_text_is_a_text() {
    let content = content_of(&text_message("hello")).unwrap();
    assert_eq!((content.kind, content.text.as_str(), content.media.is_empty()), ("text", "hello", true));
}

#[test]
fn a_photo_keeps_its_caption_type_and_media_part() {
    let content = content_of(&photo("the view")).unwrap();
    assert_eq!((content.kind, content.text.as_str(), content.mime.as_str()), ("image", "the view", "image/jpeg"));
    let media = wa::Message::decode_from_slice(&content.media).unwrap();
    assert_eq!(media.image_message.as_option().and_then(|i| i.caption.as_deref()), Some("the view"));
}

#[test]
fn a_document_keeps_its_file_name() {
    let mut document = wa::message::DocumentMessage::default();
    document.file_name = Some("invoice.pdf".into());
    let mut m = wa::Message::default();
    m.document_message = MessageField::some(document);
    let content = content_of(&m).unwrap();
    assert_eq!((content.kind, content.file_name.as_str()), ("document", "invoice.pdf"));
}

#[test]
fn a_location_shows_as_text() {
    let mut location = wa::message::LocationMessage::default();
    location.name = Some("Cafe".into());
    location.address = Some("Main St".into());
    let mut m = wa::Message::default();
    m.location_message = MessageField::some(location);
    let content = content_of(&m).unwrap();
    assert_eq!((content.kind, content.text.as_str()), ("other", "Location: Cafe Main St"));
}

#[test]
fn a_reaction_shows_nothing() {
    let mut m = wa::Message::default();
    m.reaction_message = MessageField::some(wa::message::ReactionMessage::default());
    assert_eq!(content_of(&m), None);
}

fn change(kind: ChangeType, edited: Option<wa::Message>) -> wa::message::ProtocolMessage {
    let mut key = wa::MessageKey::default();
    key.id = Some("ABC".into());
    let mut change = wa::message::ProtocolMessage::default();
    change.key = MessageField::some(key);
    change.r#type = Some(kind);
    change.edited_message = edited.map(MessageField::some).unwrap_or_default();
    change
}

#[test]
fn an_edit_gives_the_new_text_and_a_revoke_deletes() {
    let edited = edit_of(&change(ChangeType::MESSAGE_EDIT, Some(text_message("fixed"))), "c", "s", false).unwrap();
    assert_eq!(edited, Edit { conversation: "c".into(), id: "ABC".into(), sender: "s".into(), from_me: false, text: "fixed".into(), deleted: false });
    let deleted = edit_of(&change(ChangeType::REVOKE, None), "c", "s", true).unwrap();
    assert!(deleted.deleted && deleted.from_me && deleted.text.is_empty());
}

#[test]
fn service_data_reads_what_the_go_helper_wrote() {
    let media = Base64::encode_to_string(photo("old").encode_to_vec()).unwrap();
    let go = format!(r#"{{"chat":"111@s.whatsapp.net","sender":"222@lid","media":"{media}"}}"#);
    let data = ServiceData::read(&go).unwrap();
    assert_eq!((data.chat.as_str(), data.sender.as_str()), ("111@s.whatsapp.net", "222@lid"));
    assert_eq!(data.media().unwrap().image_message.as_option().and_then(|i| i.caption.as_deref()), Some("old"));
}

#[test]
fn service_data_leaves_out_media_a_message_does_not_have() {
    assert_eq!(ServiceData::new("a@s.whatsapp.net".into(), "b@s.whatsapp.net".into(), &[]).write(), r#"{"chat":"a@s.whatsapp.net","sender":"b@s.whatsapp.net"}"#);
}

#[test]
fn a_video_voice_message_and_sticker_keep_their_kind_and_type() {
    let mut video = wa::message::VideoMessage::default();
    video.caption = Some("clip".into());
    video.mimetype = Some("video/mp4".into());
    let mut audio = wa::message::AudioMessage::default();
    audio.mimetype = Some("audio/ogg".into());
    let mut sticker = wa::message::StickerMessage::default();
    sticker.mimetype = Some("image/webp".into());
    let (mut v, mut a, mut s) = (wa::Message::default(), wa::Message::default(), wa::Message::default());
    v.video_message = MessageField::some(video);
    a.audio_message = MessageField::some(audio);
    s.sticker_message = MessageField::some(sticker);
    let shown = |m: &wa::Message| {
        let c = content_of(m).unwrap();
        let media = wa::Message::decode_from_slice(&c.media).unwrap();
        (c.kind, c.text, c.mime, media == *m)
    };
    assert_eq!(shown(&v), ("video", "clip".into(), "video/mp4".into(), true));
    assert_eq!(shown(&a), ("audio", String::new(), "audio/ogg".into(), true));
    assert_eq!(shown(&s), ("sticker", String::new(), "image/webp".into(), true));
}

#[test]
fn a_contact_card_and_polls_show_as_text() {
    let mut card = wa::message::ContactMessage::default();
    card.display_name = Some("Bo".into());
    let mut m = wa::Message::default();
    m.contact_message = MessageField::some(card);
    assert_eq!(content_of(&m).unwrap().text, "Contact: Bo");
    let mut poll = wa::message::PollCreationMessage::default();
    poll.name = Some("Lunch?".into());
    let (mut first, mut third) = (wa::Message::default(), wa::Message::default());
    first.poll_creation_message = MessageField::some(poll.clone());
    third.poll_creation_message_v3 = MessageField::some(poll);
    assert_eq!((content_of(&first).unwrap().text, content_of(&third).unwrap().kind), ("Poll: Lunch?".to_string(), "other"));
}

#[test]
fn an_edit_to_nothing_shown_is_no_edit() {
    let mut change = wa::message::ProtocolMessage::default();
    change.r#type = Some(ChangeType::MESSAGE_EDIT);
    assert_eq!(edit_of(&change, "c", "s", false), None);
    change.edited_message = MessageField::some(wa::Message::default());
    assert_eq!(edit_of(&change, "c", "s", false), None);
}

#[test]
fn other_protocol_messages_are_no_edit() {
    let mut change = wa::message::ProtocolMessage::default();
    change.r#type = Some(ChangeType::EPHEMERAL_SETTING);
    assert_eq!(edit_of(&change, "c", "s", false), None);
    assert_eq!(edit_of(&wa::message::ProtocolMessage::default(), "c", "s", false), None);
}
