//! Phones subscribed to push notifications.

use super::*;

/// For the phone's Turn on notifications: the key to subscribe with, and whether the subscription with `endpoint`
/// (the phone's own, if it has one) is still saved here.
#[tauri::command(async)]
pub(crate) fn push_status(db: State<Db>, endpoint: Option<String>) -> Result<push::Status, String> {
    with_db(&db, |c| push::status(c, endpoint.as_deref()))
}

#[tauri::command(async)]
pub(crate) fn push_subscribe(
    db: State<Db>,
    endpoint: String,
    p256dh: String,
    auth: String,
    label: String,
    device: Option<String>,
) -> Result<(), String> {
    with_db(&db, |c| {
        push::subscribe(c, &endpoint, &p256dh, &auth, &label, device.as_deref())
    })
}

#[tauri::command(async)]
pub(crate) fn push_unsubscribe(db: State<Db>, endpoint: String) -> Result<(), String> {
    with_db(&db, |c| db::remove_push_subscription(c, &endpoint))
}

/// The phones getting notifications, for the Pair phone dialog. Mac window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn push_phones(db: State<Db>) -> Result<Vec<db::PushPhone>, String> {
    with_db(&db, db::push_phones)
}

/// The Mac window had a mouse move, click or key press, so phones skip notifications for a minute (push::send).
/// Mac window only: labelled Mac in access.rs, so a phone cannot silence itself.
#[tauri::command(async)]
pub(crate) fn mac_in_use() {
    push::in_use();
}

/// Mac window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn remove_push_phone(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::remove_push_phone(c, id))
}
