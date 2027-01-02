//! Google: the user's Google account, signed in to in the browser. Its Drive documents can be added to a project as
//! context (drive.rs, copies.rs), and people in the inbox saved to its contacts (contacts.rs). Gmail (inbox/gmail.rs)
//! signs in on its own, so that neither asks for what only the other needs, and each can be another account.

mod account;
pub(crate) mod api;
mod contacts;
pub(crate) mod copies;
mod drive;
pub(crate) mod sign_in;
mod token;
#[cfg(test)]
mod tests;

use tauri::{AppHandle, Manager};

pub use account::Status;
pub use drive::DriveItem;
pub use sign_in::cancel_sign_in;

use crate::oauth::{callback::Redirect, keychain::Keychain};
use crate::{with_db, Db};
use api::{send, CallError, Google};

/// The client ID of Harness's desktop app at Google. Not a secret: every sign-in link carries it.
const CLIENT_ID: &str = "133804754721-ekakfj0gv7og5989vpr236sncpru4oh7.apps.googleusercontent.com";

/// The client secret Google wants with each code and renewal, though PKCE protects the sign-in. This repository is
/// public, so the secret is not in it: the release workflow builds it in, and a dev build reads it from the Keychain.
const BUILT_IN_CLIENT_SECRET: Option<&str> = option_env!("HARNESS_GOOGLE_CLIENT_SECRET");
const CLIENT_SECRET: &str = "client_secret";

fn client_secret() -> Result<String, String> {
    choose_client_secret(BUILT_IN_CLIENT_SECRET, || DRIVE_AND_CONTACTS.keychain.read(CLIENT_SECRET))
}

/// A workflow without the secret builds in an empty one.
fn choose_client_secret(built_in: Option<&str>, in_keychain: impl FnOnce() -> Option<String>) -> Result<String, String> {
    let built_in = built_in.filter(|s| !s.is_empty()).map(String::from);
    built_in.or_else(in_keychain).ok_or_else(|| "This build of Harness cannot sign in to Google: it has no Google client secret.".into())
}

const PORTS: [u16; 3] = [53692, 53693, 53694];
static REDIRECT: Redirect = Redirect { service: "Google", activity: "sign-in", ports: &PORTS, path: "/google" };

const ACCESS: &str = "access";
const REFRESH: &str = "refresh";

const DRIVE: &str = "https://www.googleapis.com/auth/drive.readonly";
const CONTACTS: &str = "https://www.googleapis.com/auth/contacts";
const MAIL: &str = "https://www.googleapis.com/auth/gmail.modify";

/// One sign-in to a Google account, with its own tokens.
pub struct SignIn {
    /// Its page in Settings.
    page: &'static str,
    /// The settings key its account is under (account.rs).
    account_key: &'static str,
    keychain: Keychain,
    /// What it asks for, each with what that gives Harness access to. The account's email address comes with it.
    scopes: &'static [(&'static str, &'static str)],
}

/// Reading every file in Drive, for search and copies, and reading and changing contacts. A dev build keeps its tokens
/// apart from the installed app's, as Slack's does (slack.rs).
static DRIVE_AND_CONTACTS: SignIn = SignIn {
    page: "Google",
    account_key: "google_account",
    keychain: Keychain { item: if cfg!(debug_assertions) { "Harness Google (dev)" } else { "Harness Google" }, service: "Google" },
    scopes: &[(DRIVE, "Drive"), (CONTACTS, "contacts")],
};

/// Reading and sending email, and marking it read.
pub(crate) static GMAIL: SignIn = SignIn {
    page: "Gmail",
    account_key: "gmail_account",
    keychain: Keychain { item: if cfg!(debug_assertions) { "Harness Gmail (dev)" } else { "Harness Gmail" }, service: "Gmail" },
    scopes: &[(MAIL, "email")],
};

static SIGN_INS: [&SignIn; 2] = [&DRIVE_AND_CONTACTS, &GMAIL];

impl SignIn {
    /// Calls to Google as the signed-in account; an error when signed out.
    pub(crate) fn google(&self, db: &Db) -> Result<Google<'static>, CallError> {
        Ok(Google { token: token::access(self, db)?, send: &send })
    }

    /// The signed-in account's address; none when signed out.
    pub(crate) fn email(&self, db: &Db) -> Result<Option<String>, String> {
        with_db(db, |c| account::status(c, self)).map(|s| s.email)
    }
}

/// Calls to Google about Drive and contacts.
fn signed_in(db: &Db) -> Result<Google<'static>, String> {
    Ok(DRIVE_AND_CONTACTS.google(db)?)
}

pub fn sign_in(app: &AppHandle, db: &Db) -> Result<Status, String> {
    sign_in::sign_in(&DRIVE_AND_CONTACTS, app, db)
}

pub fn sign_out(db: &Db) -> Result<Status, String> {
    sign_in::sign_out(&DRIVE_AND_CONTACTS, db)
}

/// At Harness's start: makes the table of Drive copies and, when Google is `enabled` for this user, keeps them up to
/// date.
pub(crate) fn start(app: &AppHandle, enabled: bool) {
    if let Err(e) = with_db(&app.state::<Db>(), copies::create_table) {
        eprintln!("Could not make the table of Google Drive copies: {e}");
        return;
    }
    if enabled {
        copies::keep_up_to_date(app.clone());
    }
}

pub fn status(db: &Db) -> Result<Status, String> {
    with_db(db, |c| account::status(c, &DRIVE_AND_CONTACTS))
}

/// The files and folders the user opened last.
pub fn recent_drive_items(db: &Db) -> Result<Vec<DriveItem>, String> {
    drive::recent(&signed_in(db)?)
}

/// The files and folders whose name has `query`, or the one a pasted link leads to.
pub fn find_drive_items(db: &Db, query: &str) -> Result<Vec<DriveItem>, String> {
    drive::find(&signed_in(db)?, query)
}

/// Names the person with `number` in the user's Google contacts: renames their contact, or adds one.
pub fn name_contact(db: &Db, number: &str, name: &str) -> Result<(), String> {
    contacts::save_name(&signed_in(db)?, number, name)
}
