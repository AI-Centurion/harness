use grammers_client::tl;

use super::made_up::{file, file_named, message, photo, to_user, with_media, MARIA};
use crate::content::{content_of, Content};

fn shown(media: Option<tl::enums::MessageMedia>, caption: &str) -> Option<Content> {
    let mut m = message(1, to_user(MARIA), None, false, caption);
    m.media = media;
    content_of(&m)
}

#[test]
fn a_text_shows_its_text_and_an_empty_message_nothing() {
    assert_eq!(shown(None, "Hello"), Some(Content { kind: "text", text: "Hello".into(), ..Content::default() }));
    assert_eq!(shown(None, ""), None);
}

#[test]
fn a_photo_is_an_image_with_its_caption() {
    assert_eq!(shown(Some(photo()), "Our cat"), Some(Content { kind: "image", text: "Our cat".into(), mime: "image/jpeg".into(), ..Content::default() }));
}

#[test]
fn a_file_keeps_its_name_and_type() {
    let pdf = file("application/pdf", vec![file_named("invoice.pdf")], false);
    let expected = Content { kind: "document", text: "The invoice".into(), file_name: "invoice.pdf".into(), mime: "application/pdf".into() };
    assert_eq!(shown(Some(pdf), "The invoice"), Some(expected));
}

#[test]
fn stickers_videos_and_voice_messages_are_told_apart() {
    let sticker = tl::enums::DocumentAttribute::Sticker(tl::types::DocumentAttributeSticker {
        mask: false,
        alt: "🙂".into(),
        stickerset: tl::enums::InputStickerSet::Empty,
        mask_coords: None,
    });
    let audio = tl::enums::DocumentAttribute::Audio(tl::types::DocumentAttributeAudio { voice: false, duration: 3, title: None, performer: None, waveform: None });
    let video = tl::enums::DocumentAttribute::Video(tl::types::DocumentAttributeVideo {
        round_message: false,
        supports_streaming: true,
        nosound: false,
        duration: 2.0,
        w: 1,
        h: 1,
        preload_prefix_size: None,
        video_start_ts: None,
        video_codec: None,
    });
    let kind = |media| shown(Some(media), "").unwrap().kind;
    assert_eq!(kind(file("image/webp", vec![sticker], false)), "sticker");
    assert_eq!(kind(file("audio/mpeg", vec![audio], false)), "audio");
    assert_eq!(kind(file("video/mp4", vec![video], false)), "video");
    assert_eq!(kind(file("audio/ogg", Vec::new(), true)), "audio");
}

#[test]
fn a_contact_or_a_location_is_a_line_of_text() {
    let contact = tl::enums::MessageMedia::Contact(tl::types::MessageMediaContact {
        phone_number: "+4420".into(),
        first_name: "Ana".into(),
        last_name: String::new(),
        vcard: String::new(),
        user_id: 5,
    });
    assert_eq!(shown(Some(contact), "").unwrap(), Content { kind: "other", text: "Contact: Ana".into(), ..Content::default() });
    let location = tl::enums::MessageMedia::Geo(tl::types::MessageMediaGeo { geo: tl::enums::GeoPoint::Empty });
    assert_eq!(shown(Some(location), "").unwrap().text, "Location");
}

#[test]
fn media_harness_cannot_show_falls_back_to_the_text() {
    let m = with_media(message(1, to_user(MARIA), None, false, "See this"), tl::enums::MessageMedia::Unsupported);
    assert_eq!(content_of(&m).unwrap().kind, "text");
}
