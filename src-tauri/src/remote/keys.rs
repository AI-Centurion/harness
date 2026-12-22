//! This Mac's two long-term keys, made the first time the link starts and kept in the settings table: an Ed25519 key
//! whose public half names its room on the relay and whose signature claims it, and an X25519 key for the Noise
//! handshake, whose public half goes in the pairing and invite links.

use openssl::pkey::{Id, PKey, Private};
use openssl::sign::Signer;

use super::*;

pub(super) const ROOM_KEY: &str = "relay_room_key";
pub(super) const NOISE_KEY: &str = "relay_noise_key";

pub(crate) struct Keys {
    room_key: PKey<Private>,
    /// The room's name: the Ed25519 public key, base64url.
    pub(crate) room: String,
    pub(super) noise_private: Vec<u8>,
    /// The X25519 public key, base64url.
    pub(crate) noise_public: String,
}

impl Keys {
    /// Signs `text` with the room key, base64url.
    pub(super) fn sign(&self, text: &str) -> Result<String, String> {
        let mut signer = Signer::new_without_digest(&self.room_key).map_err(|e| e.to_string())?;
        signer
            .sign_oneshot_to_vec(text.as_bytes())
            .map(|s| b64url(&s))
            .map_err(|e| e.to_string())
    }
}

/// The keys, read from the settings table, or made and saved there the first time.
pub(crate) fn keys(app: &AppHandle) -> Result<Arc<Keys>, String> {
    let remote = app.state::<Remote>();
    if let Some(k) = remote.keys.get() {
        return Ok(k.clone());
    }
    let keys = Arc::new(with_db(&app.state::<Db>(), load_keys)?);
    Ok(remote.keys.get_or_init(|| keys).clone())
}

pub(super) fn load_keys(c: &Connection) -> Result<Keys, String> {
    let room_key = PKey::private_key_from_raw_bytes(
        &saved_key(c, ROOM_KEY, PKey::generate_ed25519)?,
        Id::ED25519,
    )
    .map_err(|e| e.to_string())?;
    let noise_key = PKey::private_key_from_raw_bytes(
        &saved_key(c, NOISE_KEY, PKey::generate_x25519)?,
        Id::X25519,
    )
    .map_err(|e| e.to_string())?;
    let public = |k: &PKey<Private>| {
        k.raw_public_key()
            .map(|p| b64url(&p))
            .map_err(|e| e.to_string())
    };
    Ok(Keys {
        room: public(&room_key)?,
        noise_public: public(&noise_key)?,
        noise_private: noise_key.raw_private_key().map_err(|e| e.to_string())?,
        room_key,
    })
}

fn saved_key(
    c: &Connection,
    name: &str,
    generate: fn() -> Result<PKey<Private>, openssl::error::ErrorStack>,
) -> Result<Vec<u8>, String> {
    if let Some(saved) = db::get_setting(c, name)? {
        return from_b64url(&saved);
    }
    let raw = generate()
        .and_then(|k| k.raw_private_key())
        .map_err(|e| e.to_string())?;
    db::set_setting(c, name, &b64url(&raw))?;
    Ok(raw)
}

pub(crate) fn b64url(bytes: &[u8]) -> String {
    use ct_codecs::{Base64UrlSafeNoPadding, Encoder};
    Base64UrlSafeNoPadding::encode_to_string(bytes).unwrap_or_default()
}

pub(crate) fn from_b64url(text: &str) -> Result<Vec<u8>, String> {
    use ct_codecs::{Base64UrlSafeNoPadding, Decoder};
    Base64UrlSafeNoPadding::decode_to_vec(text, None).map_err(|e| e.to_string())
}

pub(crate) fn random_bytes<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0u8; N];
    openssl::rand::rand_bytes(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// What the database keeps of a pairing code or invite link: its SHA-256, so a copy of the database pairs nobody.
pub(crate) fn code_hash(code: &str) -> String {
    openssl::sha::sha256(code.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
