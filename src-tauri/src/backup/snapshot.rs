//! The database copy a backup starts from, taken with SQLite's online backup API, the emptying of the tables no copy
//! keeps, and the plain copy's blanking of every secret the database holds.

use std::path::Path;

use rusqlite::{Connection, OpenFlags, MAIN_DB};

/// A secret in the database, which the plain copy blanks.
pub(super) enum Secret {
    /// A whole table, whose rows the plain copy drops.
    Table(&'static str),
    /// A settings row, whose value the plain copy empties.
    Setting(&'static str),
}

/// Every secret the database holds. The Slack tokens, the Claude and DeepSeek accounts' tokens and keys, and the
/// secrets agents ask for are not here: they live in the Keychain or in short-lived files, never in the database.
pub(super) const SECRETS: &[Secret] = &[
    // The phones' notification endpoints and their keys: anyone holding them can send this user's phones notifications.
    Secret::Table("push_subscriptions"),
    // The commands agents ran: one may hold a password or a token typed into it.
    Secret::Table("command_runs"),
    // The Mac's private keys for the relay room and the Noise tunnel (remote/keys.rs): anyone holding them can pose as
    // this Mac to its phones and the people invited.
    Secret::Setting("relay_room_key"),
    Secret::Setting("relay_noise_key"),
    // The private key that signs the notifications (push.rs).
    Secret::Setting("push_vapid_key"),
    // The extra accounts' names, kinds and pauses (harness-core accounts.rs); their tokens are in the Keychain.
    Secret::Setting("claude_accounts"),
    Secret::Setting("claude_account_kinds"),
    Secret::Setting("claude_accounts_paused"),
    // The Jira site and the email signed in to it (commands/jira.rs); the API token is in the Keychain.
    Secret::Setting("jira_account"),
];

/// The tables no copy keeps: each caches what GitHub or Jira holds, and the app fetches it again when it is missing.
pub(super) const CACHES: &[&str] = &[
    // Each pull request's page as last fetched, with its diff: most of the database's size.
    "pr_views",
    // Each GitHub and Jira issue as last fetched, with its comments.
    "issue_views",
];

/// Words that make a setting's key, a table's or a column's name look like it holds a secret, taken by `_`-separated
/// part: a setting whose key has one is blanked even when `SECRETS` does not name it.
pub(super) const SECRET_WORDS: &[&str] = &[
    "token",
    "secret",
    "key",
    "password",
    "passphrase",
    "credential",
    "credentials",
    "auth",
];

/// Whether `name` has a part that is one of `SECRET_WORDS`.
pub(super) fn looks_secret(name: &str) -> bool {
    name.to_lowercase()
        .split(['_', '-', ':'])
        .any(|part| SECRET_WORDS.contains(&part))
}

/// Copies the database at `live` to `to` with SQLite's online backup API, which reads a consistent state however the
/// app writes meanwhile, without taking the app's own connection.
pub(super) fn take(live: &Path, to: &Path) -> Result<(), String> {
    let _ = std::fs::remove_file(to);
    let source = Connection::open_with_flags(live, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    source
        .backup(MAIN_DB, to, None::<fn(rusqlite::backup::Progress)>)
        .map_err(|e| format!("Could not copy the database: {e}"))?;
    // A single file: the copy keeps the live database's WAL mode otherwise.
    let copy = Connection::open(to).map_err(|e| e.to_string())?;
    copy.query_row("PRAGMA journal_mode = DELETE", [], |_| Ok(()))
        .map_err(|e| e.to_string())
}

/// Empties every table in `CACHES` in the database at `path`, then rewrites the file without the freed pages.
pub(super) fn empty_caches(path: &Path) -> Result<(), String> {
    let c = Connection::open(path).map_err(|e| e.to_string())?;
    let err = |e: rusqlite::Error| format!("Could not leave the caches out of the backup: {e}");
    for table in CACHES {
        c.execute(&format!("DELETE FROM \"{table}\""), [])
            .map_err(err)?;
    }
    c.execute_batch("VACUUM").map_err(err)
}

/// Blanks every secret in the database at `path` (`SECRETS`, and any setting whose key `looks_secret`), then rewrites
/// the file, so no blanked value is left in its free pages.
pub(super) fn blank_secrets(path: &Path) -> Result<(), String> {
    let c = Connection::open(path).map_err(|e| e.to_string())?;
    let err = |e: rusqlite::Error| format!("Could not blank the secrets in the plain copy: {e}");
    for secret in SECRETS {
        match secret {
            Secret::Table(table) => c.execute(&format!("DELETE FROM \"{table}\""), []).map(drop),
            Secret::Setting(key) => c
                .execute("UPDATE settings SET value = '' WHERE key = ?1", [key])
                .map(drop),
        }
        .map_err(err)?;
    }
    let keys: Vec<String> = c
        .prepare("SELECT key FROM settings")
        .and_then(|mut s| s.query_map([], |r| r.get(0))?.collect())
        .map_err(err)?;
    for key in keys.iter().filter(|k| looks_secret(k)) {
        c.execute("UPDATE settings SET value = '' WHERE key = ?1", [key])
            .map_err(err)?;
    }
    c.execute_batch("VACUUM").map_err(err)
}
