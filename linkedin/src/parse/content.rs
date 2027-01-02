//! A message's photo or file, from its `renderContent`, with what `download` needs to fetch it later.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::text_of;

/// What a message's service_data holds: where its file is.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct FileLocation {
    pub url: String,
}

#[derive(Debug, PartialEq, Default)]
pub struct Attachment {
    /// image, video, audio or document.
    pub kind: String,
    pub file_name: String,
    pub mime: String,
    /// JSON of a `FileLocation`.
    pub service_data: String,
}

/// The first photo or file among a message's content.
pub fn attachment(render_content: &Value) -> Option<Attachment> {
    render_content.as_array()?.iter().find_map(one)
}

fn one(content: &Value) -> Option<Attachment> {
    if let Some(image) = content["vectorImage"].as_object() {
        let largest = image
            .get("artifacts")?
            .as_array()?
            .iter()
            .max_by_key(|a| a["width"].as_i64().unwrap_or(0))?;
        let url = format!(
            "{}{}",
            image.get("rootUrl")?.as_str()?,
            largest["fileIdentifyingUrlPathSegment"].as_str()?
        );
        return Some(located("image", "photo.jpg", "image/jpeg", url));
    }
    let file = &content["file"];
    if let Some(url) = file["url"].as_str() {
        let mime = file["mediaType"]
            .as_str()
            .unwrap_or("application/octet-stream");
        let kind = if mime.starts_with("image/") {
            "image"
        } else {
            "document"
        };
        let name = text_of(&file["name"]);
        return Some(located(
            kind,
            if name.is_empty() { "file" } else { &name },
            mime,
            url.into(),
        ));
    }
    if let Some(url) = content["audio"]["url"].as_str() {
        return Some(located(
            "audio",
            "voice-message.m4a",
            "audio/mp4",
            url.into(),
        ));
    }
    let stream = &content["video"]["progressiveStreams"][0];
    if let Some(url) = stream["streamingLocations"][0]["url"].as_str() {
        return Some(located(
            "video",
            "video.mp4",
            stream["mediaType"].as_str().unwrap_or("video/mp4"),
            url.into(),
        ));
    }
    None
}

fn located(kind: &str, file_name: &str, mime: &str, url: String) -> Attachment {
    let service_data = serde_json::to_string(&FileLocation { url }).unwrap_or_default();
    Attachment {
        kind: kind.into(),
        file_name: file_name.into(),
        mime: mime.into(),
        service_data,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_photo_is_its_largest_size_and_a_file_keeps_its_name_and_type() {
        let photo = json!([{ "vectorImage": { "rootUrl": "https://media.test/p/", "artifacts": [{ "width": 100, "fileIdentifyingUrlPathSegment": "small" }, { "width": 800, "fileIdentifyingUrlPathSegment": "large" }] } }]);
        let found = attachment(&photo).unwrap();
        assert_eq!(
            (found.kind.as_str(), found.service_data.as_str()),
            ("image", r#"{"url":"https://media.test/p/large"}"#)
        );
        let file = json!([{ "file": { "url": "https://l.test/dms/f", "name": "Lease.pdf", "mediaType": "application/pdf" } }]);
        assert_eq!(
            attachment(&file).map(|a| (a.kind, a.file_name, a.mime)),
            Some((
                "document".into(),
                "Lease.pdf".into(),
                "application/pdf".into()
            ))
        );
        let video = json!([{ "video": { "progressiveStreams": [{ "streamingLocations": [{ "url": "https://v.test/1" }], "mediaType": "video/mp4" }] } }]);
        assert_eq!(attachment(&video).map(|a| a.kind), Some("video".into()));
        assert_eq!(attachment(&json!([{ "hostUrnData": {} }])), None);
    }
}
