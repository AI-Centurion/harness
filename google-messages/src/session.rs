//! The saved session (PROTOCOL.md section 6): keys, access token, addresses and cookies. It gives full access to the
//! account's messages, so only the user can read it.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::crypto::RequestKeys;
use crate::crypto::refresh_key::JsonWebKey;
use crate::private_files;

/// This helper's session, under a name of its own so that it never opens the Go helper's.
pub const SESSION_FILE: &str = "google-messages-session.json";

/// A device on the relay: {1 user number, 2 source ID, 3 network}.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct DeviceAddress {
    pub user_number: i64,
    pub source_id: String,
    pub network: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Session {
    #[serde(with = "hex_key")]
    pub request_aes_key: [u8; 32],
    #[serde(with = "hex_key")]
    pub request_hmac_key: [u8; 32],
    pub refresh_key: Option<JsonWebKey>,
    pub browser: DeviceAddress,
    pub phone: DeviceAddress,
    #[serde(with = "hex_bytes")]
    pub access_token: Vec<u8>,
    /// Milliseconds since 1970.
    pub access_token_expiry: i64,
    /// Microseconds.
    pub access_token_lifetime: i64,
    /// From the account configuration.
    pub session_id: String,
    /// The phone's registration ID: where requests to it go.
    pub destination_id: String,
    pub phone_id: u64,
    /// Milliseconds since 1970.
    pub paired_at: i64,
    pub pairing_attempt_id: String,
    pub cookies: BTreeMap<String, String>,
    /// The account's email address, shown to the user as the linked account.
    pub account: String,
}

impl Session {
    pub fn request_keys(&self) -> RequestKeys {
        RequestKeys {
            aes: self.request_aes_key,
            hmac: self.request_hmac_key,
        }
    }

    pub fn set_request_keys(&mut self, keys: &RequestKeys) {
        self.request_aes_key = keys.aes;
        self.request_hmac_key = keys.hmac;
    }

    pub fn load(folder: &Path) -> Result<Option<Session>, String> {
        match std::fs::read(folder.join(SESSION_FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|e| {
                format!(
                    "The saved Google Messages session is unreadable: {}",
                    crate::exchange::command::json_error_without_values(&e)
                )
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!(
                "Could not read the saved Google Messages session: {e}"
            )),
        }
    }

    pub fn save(&self, folder: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        private_files::write(&folder.join(SESSION_FILE), &bytes)
            .map_err(|e| format!("Could not save the Google Messages session: {e}"))
    }

    pub fn delete(folder: &Path) {
        private_files::remove_if_present(&folder.join(SESSION_FILE));
    }
}

mod hex_bytes {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(from)?;
        (0..text.len())
            .step_by(2)
            .map(|i| {
                text.get(i..i + 2)
                    .and_then(|pair| u8::from_str_radix(pair, 16).ok())
                    .ok_or_else(|| serde::de::Error::custom("not hex"))
            })
            .collect()
    }
}

mod hex_key {
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(key: &[u8; 32], to: S) -> Result<S::Ok, S::Error> {
        super::hex_bytes::serialize(key, to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<[u8; 32], D::Error> {
        super::hex_bytes::deserialize(from)?
            .try_into()
            .map_err(|_| serde::de::Error::custom("a key is 32 bytes"))
    }
}
