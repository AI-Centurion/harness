//! Google: signing in and out, picking Drive documents for a project, and naming a contact. Only for the users
//! messaging is on for (feature_flags.rs), while Harness is not verified by Google.

use tauri::{AppHandle, State};

use crate::google::{self, DriveItem, Status};
use crate::inbox::store::{self, Conversation};
use crate::inbox::MessagingEnabled;
use crate::{home, with_db, Db};

/// The signed-in account; none while Google is off for this user.
#[tauri::command(async)]
pub(crate) fn google_status(db: State<Db>, enabled: State<MessagingEnabled>) -> Result<Status, String> {
    if !enabled.0 {
        return Ok(Status { email: None });
    }
    google::status(&db)
}

/// Opens Google's page in the browser and waits, up to five minutes, for the browser to come back.
#[tauri::command(async)]
pub(crate) fn google_sign_in(app: AppHandle, db: State<Db>, enabled: State<MessagingEnabled>) -> Result<Status, String> {
    if !enabled.0 {
        return Err("Google is not available yet.".into());
    }
    google::sign_in(&app, &db)
}

#[tauri::command(async)]
pub(crate) fn google_cancel_sign_in() {
    google::cancel_sign_in()
}

#[tauri::command(async)]
pub(crate) fn google_sign_out(db: State<Db>) -> Result<Status, String> {
    google::sign_out(&db)
}

/// The Drive files and folders the user opened last.
#[tauri::command(async)]
pub(crate) fn recent_drive_items(db: State<Db>) -> Result<Vec<DriveItem>, String> {
    google::recent_drive_items(&db)
}

/// The Drive files and folders named like `query`, or the one it is a link to.
#[tauri::command(async)]
pub(crate) fn find_drive_items(db: State<Db>, query: String) -> Result<Vec<DriveItem>, String> {
    google::find_drive_items(&db, &query)
}

/// Copies the Drive file or folder `file` into the project `id`'s context; false if it was there already.
#[tauri::command(async)]
pub(crate) fn add_drive_context(app: AppHandle, db: State<Db>, id: String, file: String) -> Result<bool, String> {
    let added = google::copies::add(&db, &home(&app)?, &id, &file)?;
    crate::queue::nudge();
    Ok(added)
}

/// Saves `name` for the person in the conversation, in the user's Google contacts and on the tab.
#[tauri::command(async)]
pub(crate) fn name_inbox_contact(db: State<Db>, conversation: i64, name: String) -> Result<Conversation, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Type a name.".into());
    }
    let number = with_db(&db, |c| store::conversation(c, conversation))?.number.ok_or("Harness does not know this person's phone number.")?;
    google::name_contact(&db, &number, name)?;
    with_db(&db, |c| store::set_given_name(c, conversation, name).and_then(|_| store::conversation(c, conversation)))
}
