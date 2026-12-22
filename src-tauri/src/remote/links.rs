//! The pairing links the Pair phone dialog shows as a QR code, and the invite links the Invite dialog makes. Each
//! opens this Mac's room on the relay; after `#` it holds a one-time code and this Mac's Noise public key, which the
//! browser keeps. The part after `#` never leaves the browser, so the relay never sees either.

use super::*;

/// The address of this Mac's room on the relay.
pub fn room_url(app: &AppHandle) -> Result<String, String> {
    let origin = relay_origin(app)
        .ok_or("Set up the relay first, in Settings → Remote connection on the Mac.")?;
    Ok(format!("{origin}/m/{}/", keys(app)?.room))
}

/// A one-time link that pairs a phone with `access` (`full` or `read`), for `shared::PAIRING_CODE_MINUTES`.
pub fn pairing_link(app: &AppHandle, access: &str) -> Result<String, String> {
    let code = b64url(&random_bytes::<16>()?);
    with_db(&app.state::<Db>(), |c| {
        shared::add_pairing_code(c, &code_hash(&code), access)
    })?;
    Ok(format!(
        "{}#pair={code}.{}",
        room_url(app)?,
        keys(app)?.noise_public
    ))
}

/// A one-time link that invites whoever opens it first to chat `chat`.
pub fn invite_link(app: &AppHandle, chat: i64) -> Result<String, String> {
    let code = b64url(&random_bytes::<16>()?);
    with_db(&app.state::<Db>(), |c| {
        shared::add_invite_link(c, chat, &code_hash(&code))
    })?;
    Ok(format!(
        "{}#invite={code}.{}",
        room_url(app)?,
        keys(app)?.noise_public
    ))
}
