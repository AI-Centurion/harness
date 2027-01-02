//! Uploading an encrypted file to the relay, for the phone to fetch and send on (PROTOCOL.md 12.4).

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::client::Client;
use crate::client::relay_calls::GoogleCall;
use crate::client::requests::device_address;
use crate::crypto::new_uuid;
use crate::transport::addresses::UPLOAD;
use crate::transport::headers::RequestKind;
use crate::wire::{Fields, Message};

const FORM: &str = "application/x-www-form-urlencoded;charset=UTF-8";

/// Uploads `encrypted` and gives the file's ID at the relay.
pub fn upload(client: &Client, encrypted: &[u8], mime: &str) -> Result<String, String> {
    let sizes = vec![
        (
            "x-goog-upload-header-content-length".to_string(),
            encrypted.len().to_string(),
        ),
        (
            "x-goog-upload-header-content-type".to_string(),
            mime.to_string(),
        ),
    ];
    let start = Message::new(3)
        .int(1, 1)
        .message(2, client.request_header(&new_uuid()))
        .message(3, device_address(&client.session().phone));
    let mut start_headers = sizes.clone();
    start_headers.push(("x-goog-upload-protocol".into(), "resumable".into()));
    start_headers.push(("x-goog-upload-command".into(), "start".into()));
    let started = client
        .call_google(&GoogleCall {
            method: "POST",
            url: UPLOAD.into(),
            kind: RequestKind::Relay(FORM),
            extra_headers: start_headers,
            body: STANDARD.encode(start.to_binary()).into_bytes(),
            identity: None,
        })
        .map_err(|e| format!("Could not start the upload: {}", e.for_user()))?;
    let address = started
        .header("x-goog-upload-url")
        .ok_or("Google gave no address to upload to.")?
        .to_string();
    let mut send_headers = sizes;
    send_headers.push(("x-goog-upload-command".into(), "upload, finalize".into()));
    send_headers.push(("x-goog-upload-offset".into(), "0".into()));
    let sent = client
        .call_google(&GoogleCall {
            method: "POST",
            url: address,
            kind: RequestKind::Relay(FORM),
            extra_headers: send_headers,
            body: encrypted.to_vec(),
            identity: None,
        })
        .map_err(|e| format!("Could not upload the file: {}", e.for_user()))?;
    let file_id = uploaded_file_id(&sent.body);
    if file_id.is_empty() {
        return Err("Google gave no ID for the uploaded file.".into());
    }
    Ok(file_id)
}

/// The answer is binary protobuf {1 {1 file ID}}, possibly as base64 text.
fn uploaded_file_id(body: &[u8]) -> String {
    let direct = Fields::parse(body)
        .map(|f| f.message(1).text(1))
        .unwrap_or_default();
    if !direct.is_empty() {
        return direct;
    }
    let text = String::from_utf8_lossy(body);
    let decoded = crate::wire::decode_base64(text.trim());
    Fields::parse(&decoded)
        .map(|f| f.message(1).text(1))
        .unwrap_or_default()
}
