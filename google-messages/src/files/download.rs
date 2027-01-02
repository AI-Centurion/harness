//! Fetching a received photo or file when the user opens it (PROTOCOL.md 12.5 and 12.6).

use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::file_reference::FileReference;
use super::safe_names::kept_file_path;
use crate::client::relay_calls::{GoogleCall, JSON_ARRAY};
use crate::client::{Client, FILES_FOLDER};
use crate::crypto::file_pieces::decrypt_file;
use crate::crypto::new_uuid;
use crate::private_files;
use crate::transport::addresses::UPLOAD;
use crate::transport::headers::RequestKind;
use crate::wire::Message;

const GET_FULL_FILE: i64 = 36;

/// The path of the message's file, fetched from the relay the first time.
pub fn download(
    client: &Client,
    conversation: &str,
    message_id: &str,
    service_data: &str,
) -> Result<PathBuf, String> {
    let reference = FileReference::from_service_data(service_data)?;
    let folder = client.folder.join(FILES_FOLDER);
    let file = kept_file_path(&folder, conversation, message_id, "");
    if file.exists() {
        return Ok(file);
    }
    let content = if reference.inline.is_empty() {
        fetch(client, &reference)?
    } else {
        reference.inline_bytes()
    };
    private_files::create_folder(&folder)
        .and_then(|_| private_files::write(&file, &content))
        .map_err(|e| format!("Could not keep the file: {e}"))?;
    Ok(file)
}

fn fetch(client: &Client, reference: &FileReference) -> Result<Vec<u8>, String> {
    let reference = if reference.file_id.is_empty() {
        ask_for_full_file(client, reference)?
    } else {
        reference.clone()
    };
    let metadata = Message::new(2)
        .message(
            1,
            Message::new(2)
                .text(1, reference.file_id.clone())
                .boolean(2, true),
        )
        .message(2, client.request_header(&new_uuid()));
    let call = GoogleCall {
        method: "GET",
        url: UPLOAD.into(),
        kind: RequestKind::Relay(JSON_ARRAY),
        extra_headers: vec![(
            "x-goog-download-metadata".into(),
            STANDARD.encode(metadata.to_binary()),
        )],
        body: Vec::new(),
        identity: None,
    };
    let encrypted = client.call_google(&call).map_err(|e| e.for_user())?.body;
    let key = reference.key_bytes();
    if key.is_empty() {
        log::warn!("a received file had no file key");
        return Ok(encrypted);
    }
    decrypt_file(&key, &encrypted)
}

/// Asks the phone for the file when only a preview, or nothing, was uploaded yet.
fn ask_for_full_file(client: &Client, reference: &FileReference) -> Result<FileReference, String> {
    let body = Message::new(2)
        .text(1, reference.message_id.clone())
        .text(2, reference.part_id.clone());
    let reply = client.ask_phone(GET_FULL_FILE, Some(body), true)?;
    let message = reply.message(1);
    let part = message
        .messages(10)
        .into_iter()
        .find(|p| p.text(1) == reference.part_id || reference.part_id.is_empty())
        .unwrap_or_default();
    let found = FileReference::from_part(&reference.message_id, &part);
    if !found.is_ready() {
        return Err("The phone has not sent this file yet. Open the message on the phone.".into());
    }
    Ok(found)
}
