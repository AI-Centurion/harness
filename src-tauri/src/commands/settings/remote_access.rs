//! Phone access: turning it on and off, and how the link to the relay is.

use super::*;

/// Phone access, sharing and the link to the relay (see remote.rs), looked up again each time Settings asks.
#[tauri::command(async)]
pub(crate) fn remote_access(app: AppHandle) -> Result<remote::Status, String> {
    remote::status(&app)
}

/// Saved and applied at once, not with the rest of Settings.
#[tauri::command(async)]
pub(crate) fn set_remote_access(app: AppHandle, db: State<Db>, on: bool) -> Result<remote::Status, String> {
    with_db(&db, |c| db::set_setting(c, remote::ON, &on.to_string()))?;
    remote::switched(&app)
}

/// Signs in to Cloudflare and moves this Mac's room to a relay deployed on the owner's account (remote/own_relay.rs).
#[tauri::command(async)]
pub(crate) fn set_up_own_relay(app: AppHandle) -> Result<remote::Status, String> {
    remote::own_relay::set_up(&app).inspect_err(|e| eprintln!("own relay setup failed: {e}"))?;
    remote::status(&app)
}

#[tauri::command(async)]
pub(crate) fn cancel_own_relay_sign_in() {
    remote::own_relay::cancel_sign_in()
}

/// Moves this Mac's room back to the shared relay.
#[tauri::command(async)]
pub(crate) fn use_shared_relay(app: AppHandle) -> Result<remote::Status, String> {
    remote::own_relay::use_shared(&app)?;
    remote::status(&app)
}
