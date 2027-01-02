//! What a message shows: its kind, text and file. The file itself is fetched only when Harness asks for it.

use grammers_client::tl;

#[derive(Debug, Default, PartialEq)]
pub struct Content {
    pub kind: &'static str,
    pub text: String,
    pub file_name: String,
    pub mime: String,
}

fn shown(kind: &'static str, text: String) -> Option<Content> {
    Some(Content { kind, text, ..Content::default() })
}

/// Reads what a message shows; None for one that shows nothing Harness can show.
pub fn content_of(m: &tl::types::Message) -> Option<Content> {
    let text = m.message.clone();
    let from_media = match &m.media {
        Some(tl::enums::MessageMedia::Photo(p)) if p.photo.is_some() => Some(Content { kind: "image", text: text.clone(), mime: "image/jpeg".into(), ..Content::default() }),
        Some(tl::enums::MessageMedia::Document(d)) => d.document.as_ref().and_then(|doc| document(doc, d, &text)),
        Some(tl::enums::MessageMedia::Geo(_)) => shown("other", "Location".into()),
        Some(tl::enums::MessageMedia::GeoLive(_)) => shown("other", "Live location".into()),
        Some(tl::enums::MessageMedia::Venue(v)) => shown("other", format!("Location: {} {}", v.title, v.address)),
        Some(tl::enums::MessageMedia::Contact(c)) => shown("other", format!("Contact: {} {}", c.first_name, c.last_name).trim_end().into()),
        Some(tl::enums::MessageMedia::Poll(p)) => {
            let tl::enums::Poll::Poll(poll) = &p.poll;
            let tl::enums::TextWithEntities::Entities(question) = &poll.question;
            shown("other", format!("Poll: {}", question.text))
        }
        _ => None,
    };
    from_media.or_else(|| (!text.is_empty()).then(|| Content { kind: "text", text, ..Content::default() }))
}

/// A sticker, video, voice message or other file.
fn document(document: &tl::enums::Document, media: &tl::types::MessageMediaDocument, caption: &str) -> Option<Content> {
    let tl::enums::Document::Document(d) = document else { return None };
    let mut content = Content { kind: "document", text: caption.into(), mime: d.mime_type.clone(), ..Content::default() };
    for attribute in &d.attributes {
        match attribute {
            tl::enums::DocumentAttribute::Filename(f) => content.file_name = f.file_name.clone(),
            tl::enums::DocumentAttribute::Sticker(_) => content.kind = "sticker",
            tl::enums::DocumentAttribute::Video(_) if content.kind == "document" => content.kind = "video",
            tl::enums::DocumentAttribute::Audio(_) if content.kind == "document" => content.kind = "audio",
            _ => {}
        }
    }
    if media.voice {
        content.kind = "audio";
    } else if media.video || media.round {
        content.kind = "video";
    }
    Some(content)
}
