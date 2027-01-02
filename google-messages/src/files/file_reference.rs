//! What a message's `service_data` holds for its photo or file: everything `download` needs.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

use crate::wire::Fields;

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct FileReference {
    /// The file's ID at the relay; empty while the phone has not uploaded it.
    pub file_id: String,
    /// The file key, base64; empty for a file that is not encrypted.
    pub key: String,
    /// The phone's message and part, to ask for the file again.
    pub message_id: String,
    pub part_id: String,
    /// Small content sent inside the message, base64.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub inline: String,
}

impl FileReference {
    /// From a message part's file (PROTOCOL.md 12.1).
    pub fn from_part(message_id: &str, part: &Fields) -> FileReference {
        let file = part.message(3);
        FileReference {
            file_id: file.text(2),
            key: STANDARD.encode(file.bytes(11)),
            message_id: message_id.into(),
            part_id: part.text(1),
            inline: STANDARD.encode(file.bytes(7)),
        }
    }

    /// The file is there to download.
    pub fn is_ready(&self) -> bool {
        !self.file_id.is_empty() || !self.inline.is_empty()
    }

    pub fn to_service_data(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_service_data(service_data: &str) -> Result<FileReference, String> {
        serde_json::from_str(service_data).map_err(|_| "This message has no file.".to_string())
    }

    pub fn key_bytes(&self) -> Vec<u8> {
        STANDARD.decode(&self.key).unwrap_or_default()
    }

    pub fn inline_bytes(&self) -> Vec<u8> {
        STANDARD.decode(&self.inline).unwrap_or_default()
    }
}
