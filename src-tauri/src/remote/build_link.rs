//! The link that opens a development copy of Harness built in a cloud environment (tools/contribute.rs). It comes
//! from one secret the Mac makes: the copy derives its room key, its Noise key and the link's key from it, so the Mac
//! writes the link before the copy has started and the copy needs nothing else. The link's key lets in every browser
//! that brings it with Full access and no one asked (access.rs `admit`); it stops working when the copy's cloud
//! environment is deleted, which happens when the issue's pull request closes.

use openssl::pkey::{Id, PKey};

use super::*;

/// 32 bytes made from `secret` for one `purpose`, so no derived key gives away another.
fn derived(secret: &str, purpose: &str) -> [u8; 32] {
    openssl::sha::sha256(format!("harness-build-{purpose}:{secret}").as_bytes())
}

/// The key the link carries, from which the secret cannot be found.
fn link_code(secret: &str) -> String {
    b64url(&derived(secret, "link"))
}

fn public(raw: &[u8; 32], id: Id) -> Result<String, String> {
    let key = PKey::private_key_from_raw_bytes(raw, id).map_err(|e| e.to_string())?;
    key.raw_public_key().map(|p| b64url(&p)).map_err(|e| e.to_string())
}

/// A new secret for one build.
pub(crate) fn build_secret() -> Result<String, String> {
    Ok(b64url(&random_bytes::<32>()?))
}

/// The link to the development copy started with `secret`.
pub(crate) fn build_link(secret: &str) -> Result<String, String> {
    let room = public(&derived(secret, "room"), Id::ED25519)?;
    let noise = public(&derived(secret, "noise"), Id::X25519)?;
    Ok(format!("{}/m/{room}/#key={}.{noise}", shared_relay_origin(), link_code(secret)))
}

/// Makes this copy's keys the ones `secret` gives, keeps the hash of the link's key, and turns phone access on so the
/// link to the relay runs.
pub(crate) fn seed_build_link(c: &Connection, secret: &str) -> Result<(), String> {
    db::set_setting(c, ROOM_KEY, &b64url(&derived(secret, "room")))?;
    db::set_setting(c, NOISE_KEY, &b64url(&derived(secret, "noise")))?;
    db::set_setting(c, access::LINK_KEY, &code_hash(&link_code(secret)))?;
    db::set_setting(c, ON, "true")
}
