//! The owner's own devices: pairing one, those paired, and those that asked to read.

use tauri::{AppHandle, Manager, State};

use crate::db::shared;
use crate::remote::Remote;
use crate::{with_db, Db};

/// A one-time link, shown as a QR code, that pairs a phone with `access`: `full` or `read`.
#[tauri::command(async)]
pub(crate) fn pairing_link(app: AppHandle, access: String) -> Result<String, String> {
    crate::remote::pairing_link(&app, &access)
}

#[tauri::command(async)]
pub(crate) fn list_devices(db: State<Db>) -> Result<Vec<shared::Device>, String> {
    with_db(&db, shared::devices)
}

/// Each paired phone's bytes through the relay today, against the relay's daily quota.
#[tauri::command(async)]
pub(crate) fn phone_usage(app: AppHandle) -> Result<Vec<crate::remote::PhoneUsage>, String> {
    let paired = with_db(&app.state::<Db>(), shared::devices)?;
    Ok(crate::remote::phone_usage(&app, &paired))
}

/// Gives a device `full`, `read` or `refused` access. Every tunnel closes, so the device's next one has its new access.
#[tauri::command(async)]
pub(crate) fn decide_device(app: AppHandle, key: String, access: String) -> Result<(), String> {
    with_db(&app.state::<Db>(), |c| {
        shared::set_device_access(c, &key, &access)
    })?;
    app.state::<Remote>().cut_off();
    Ok(())
}

/// Forgets a device: it needs a new pairing link to get in again. Every tunnel closes, its own with them.
#[tauri::command(async)]
pub(crate) fn remove_device(app: AppHandle, key: String) -> Result<(), String> {
    with_db(&app.state::<Db>(), |c| shared::remove_device(c, &key))?;
    app.state::<Remote>().cut_off();
    Ok(())
}
