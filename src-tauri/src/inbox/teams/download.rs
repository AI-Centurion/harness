//! A message's picture or shared file, downloaded once to Harness's folder. Both come through Graph: a shared file's
//! link is only encoded into a Graph address, so the token never goes to the link itself.

use ct_codecs::{Base64UrlSafeNoPadding, Encoder};
use tauri::{AppHandle, Manager};

use super::super::media_file::{self, MediaFile};
use super::super::store::{Conversation, Message};
use super::body::is_plain_id;
use super::messages::TeamsFile;
use super::ID;
use crate::commands::settings::data_dir;
use crate::microsoft;
use crate::oauth::encode;
use crate::Db;

pub fn download(app: &AppHandle, from: &Conversation, message: &Message) -> Result<MediaFile, String> {
    let file: TeamsFile = serde_json::from_str(&message.service_data).map_err(|_| "This message has no file.".to_string())?;
    let path = data_dir(app)?.join(ID).join(format!("{}-{}", message.id, message.media_version));
    if !path.exists() {
        let bytes = microsoft::TEAMS.graph(&app.state::<Db>())?.download(&graph_path(&from.address, &message.service_id, &file)?)?;
        std::fs::create_dir_all(path.parent().ok_or("No folder for the file.")?).map_err(|e| e.to_string())?;
        std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    }
    let mime = if message.mime.is_empty() { picture_type(&std::fs::read(&path).unwrap_or_default()) } else { message.mime.clone() };
    media_file::ready_to_open(&path, &mime, &message.file_name)
}

/// Where Graph has the file: a pasted picture under its message, a shared file by its link, as Graph's shares take it.
pub fn graph_path(chat: &str, message: &str, file: &TeamsFile) -> Result<String, String> {
    match file {
        TeamsFile::HostedContent { id } if is_plain_id(id) => Ok(format!("chats/{}/messages/{}/hostedContents/{id}/$value", encode(chat), encode(message))),
        TeamsFile::HostedContent { .. } => Err("The picture's address is not one Harness reads.".into()),
        TeamsFile::SharedFile { link } => {
            let share = Base64UrlSafeNoPadding::encode_to_string(link).map_err(|e| e.to_string())?;
            Ok(format!("shares/u!{share}/driveItem/content"))
        }
    }
}

/// The type of a picture by its first bytes; a plain file for anything else.
pub fn picture_type(bytes: &[u8]) -> String {
    let starts = |prefix: &[u8]| bytes.starts_with(prefix);
    let is_webp = bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
    match () {
        _ if starts(b"\x89PNG") => "image/png",
        _ if starts(b"\xff\xd8\xff") => "image/jpeg",
        _ if starts(b"GIF8") => "image/gif",
        _ if is_webp => "image/webp",
        _ => "application/octet-stream",
    }
    .into()
}
