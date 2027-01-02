//! A Teams chat message as the inbox keeps it. A message holds one file at most here: the first picture pasted into it,
//! or else the first file shared with it; the names of any others are added to its text.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::body;

/// Where a message's file is, as its `service_data`. Either is read through Graph (download.rs).
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TeamsFile {
    /// A picture pasted into the message, kept by Teams with it.
    HostedContent { id: String },
    /// A file shared with the message, kept in the sender's OneDrive or the team's SharePoint, at `link`.
    SharedFile { link: String },
}

#[derive(Debug, PartialEq)]
pub struct Read {
    pub id: String,
    /// The sender's id at Microsoft, and their name.
    pub sender: String,
    pub sender_name: String,
    pub from_me: bool,
    pub text: String,
    pub kind: String,
    pub file_name: String,
    pub mime: String,
    pub service_data: String,
    /// When it was sent, in seconds since 1970.
    pub sent_at: i64,
    /// When it last changed, as Graph writes times.
    pub changed_at: String,
    pub edited: bool,
    pub deleted: bool,
}

/// The message `message` of the chat, sent by the user when its sender is `me`; none for Teams' own notes, such as
/// "Sam added Priya".
pub fn read(message: &Value, me: &str) -> Option<Read> {
    if message["messageType"] != "message" {
        return None;
    }
    let user = &message["from"]["user"];
    let sender = text_of(&user["id"]);
    let html = text_of(&message["body"]["content"]);
    let mut text = body::text(&html, message["body"]["contentType"].as_str().unwrap_or("text"));
    let (file, names) = files(message, &html);
    let (kind, file_name, mime, service_data) = match file {
        Some((file, name)) => (kind_of(&file, &name), name.clone(), mime_of(&name), serde_json::to_string(&file).unwrap_or_default()),
        None => ("text".into(), String::new(), String::new(), String::new()),
    };
    if !names.is_empty() {
        text = [text, format!("Also shared: {}", names.join(", "))].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
    }
    Some(Read {
        id: text_of(&message["id"]),
        from_me: !me.is_empty() && sender == me,
        sender_name: text_of(&user["displayName"]),
        sender,
        text,
        kind,
        file_name,
        mime,
        service_data,
        sent_at: seconds(message["createdDateTime"].as_str().unwrap_or_default()),
        changed_at: text_of(&message["lastModifiedDateTime"]),
        edited: !message["lastEditedDateTime"].is_null(),
        deleted: !message["deletedDateTime"].is_null(),
    })
}

/// The message's first file with its name, and the names of the others.
fn files(message: &Value, html: &str) -> (Option<(TeamsFile, String)>, Vec<String>) {
    let pictures = body::hosted_contents(html).into_iter().map(|id| (TeamsFile::HostedContent { id }, "Picture".to_string()));
    let shared = message["attachments"].as_array().into_iter().flatten().filter(|a| a["contentType"] == "reference");
    let shared = shared.filter_map(|a| Some((TeamsFile::SharedFile { link: a["contentUrl"].as_str()?.into() }, text_of(&a["name"]))));
    let mut all = pictures.chain(shared);
    let first = all.next();
    (first, all.map(|(_, name)| name).collect())
}

fn kind_of(file: &TeamsFile, name: &str) -> String {
    let is_picture = matches!(file, TeamsFile::HostedContent { .. }) || !mime_of(name).is_empty();
    if is_picture { "image" } else { "document" }.into()
}

/// A picture's type by its name's ending; empty for any other file, or a pasted picture, whose type its bytes say.
fn mime_of(name: &str) -> String {
    let ending = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ending.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "",
    }
    .into()
}

/// A time as Graph writes it, in seconds since 1970; 0 for none.
pub fn seconds(time: &str) -> i64 {
    harness_core::timers::parse_time(time).map_or(0, |t| t.timestamp())
}

/// A time as Graph writes it, in milliseconds, for telling which of two changes is newer.
pub fn millis(time: &str) -> i64 {
    harness_core::timers::parse_time(time).map_or(0, |t| t.timestamp_millis())
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}
