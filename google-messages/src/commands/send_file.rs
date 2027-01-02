//! Sending a photo or file from a path on the Mac (PROTOCOL.md 13.2). Harness gives the path, not the content, so
//! that a large file does not pass through its 32 MiB command line.

use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::send::{Outgoing, send, text_part};
use crate::client::Client;
use crate::crypto::file_pieces::encrypt_file;
use crate::crypto::random_bytes;
use crate::exchange::{Command, Message as HarnessMessage};
use crate::files::FileReference;
use crate::files::formats::{format_for_mime, message_kind_for_mime, mime_for_file};
use crate::files::safe_names::safe_file_name;
use crate::files::upload::upload;
use crate::wire::Message;

const LARGEST_FILE: u64 = 100 * 1024 * 1024;

pub fn send_file(client: &Client, command: &Command) -> Result<(), String> {
    let path = Path::new(&command.file);
    if command.file.is_empty() || !path.is_absolute() {
        return Err("Give the full path of the file to send.".into());
    }
    let size = std::fs::metadata(path)
        .map_err(|e| format!("Could not read the file: {e}"))?
        .len();
    if size > LARGEST_FILE {
        return Err("The file is larger than 100 MiB, which Google Messages does not send.".into());
    }
    let content = std::fs::read(path).map_err(|e| format!("Could not read the file: {e}"))?;
    let given_name = if command.file_name.is_empty() {
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        command.file_name.clone()
    };
    let file_name = safe_file_name(&given_name);
    let mime = if command.mime.is_empty() {
        mime_for_file(&file_name, &content)
    } else {
        command.mime.clone()
    };
    let key: [u8; 32] = random_bytes();
    let file_id = upload(client, &encrypt_file(&key, &content), &mime)?;
    let file = Message::new(14)
        .int(1, format_for_mime(&mime))
        .text(2, file_id.clone())
        .text(4, file_name.clone())
        .int(5, content.len() as i64)
        .bytes(11, key.to_vec())
        .text(14, mime.clone());
    let mut parts = vec![Message::new(5).message(3, file)];
    if !command.text.is_empty() {
        parts.push(text_part(&command.text));
    }
    let reference = FileReference {
        file_id,
        key: STANDARD.encode(key),
        ..FileReference::default()
    };
    let shown = HarnessMessage {
        kind: message_kind_for_mime(&mime).into(),
        text: command.text.clone(),
        file_name,
        mime,
        service_data: reference.to_service_data(),
        ..HarnessMessage::default()
    };
    send(
        client,
        Outgoing {
            conversation: command.conversation.clone(),
            parts,
            shown,
        },
    )
}
