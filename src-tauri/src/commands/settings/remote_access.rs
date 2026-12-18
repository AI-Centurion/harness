//! Remote access: turning it on and off, and its token.

use super::*;

/// Phone access (see remote.rs), looked up again each time Settings asks.
#[tauri::command(async)]
pub(crate) fn remote_access(app: AppHandle) -> Result<remote::Status, String> {
    remote::refresh(&app)
}

/// Saved and applied at once, not with the rest of Settings. The first switch on makes the pairing token.
#[tauri::command(async)]
pub(crate) fn set_remote_access(
    app: AppHandle,
    db: State<Db>,
    on: bool,
) -> Result<remote::Status, String> {
    with_db(&db, |c| {
        if on && db::get_setting(c, remote::TOKEN)?.is_none() {
            db::set_setting(c, remote::TOKEN, &remote::new_token()?)?;
        }
        db::set_setting(c, remote::ON, &on.to_string())
    })?;
    remote::refresh(&app)
}

/// Replaces the pairing token, closes the terminals of devices paired with the old one and forgets their
/// notification subscriptions; their other requests are refused from now on, as each is checked against the saved token.
#[tauri::command(async)]
pub(crate) fn new_remote_token(app: AppHandle, db: State<Db>) -> Result<remote::Status, String> {
    // Phones paired with the old token stop getting notifications too.
    with_db(&db, |c| {
        db::set_setting(c, remote::TOKEN, &remote::new_token()?)?;
        db::clear_push_subscriptions(c)
    })?;
    app.state::<remote::Remote>().cut_off();
    remote::refresh(&app)
}
