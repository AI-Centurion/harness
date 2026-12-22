//! The macOS Keychain, through `/usr/bin/security`: reading and deleting an account's secret.

use super::*;

pub(super) const SECURITY: &str = "/usr/bin/security";

#[cfg(test)]
thread_local! {
    /// The program tests run in place of `security`, so they never touch the Keychain.
    pub(super) static FAKE_SECURITY: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The Keychain's command-line tool: `/usr/bin/security`, or in a test the fake it set.
pub(super) fn security() -> String {
    #[cfg(test)]
    if let Some(fake) = FAKE_SECURITY.with(|f| f.borrow().clone()) {
        return fake;
    }
    SECURITY.to_string()
}
/// Deletes account `name`'s secret from the Keychain. A secret already gone counts as deleted.
pub(super) fn delete_secret(name: &str, kind: Kind) -> Result<(), String> {
    let out = Command::new(security())
        .args(["delete-generic-password", "-s", kind.service(), "-a", name])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run {}: {e}", security()))?;
    // 44: no such item, which is the state wanted.
    if !out.status.success() && out.status.code() != Some(44) {
        return Err(format!(
            "The Keychain did not delete the {}.",
            kind.secret_name()
        ));
    }
    Ok(())
}

/// The account's token or API key, read from the Keychain; an error naming the account if it is not there.
pub(super) fn secret(name: &str, kind: Kind) -> Result<String, String> {
    let missing = || {
        format!(
            "The {} of the {} account {name} is not in the Keychain, so the session was not started. \
             Switch the project to another account in its settings, or remove the account in Settings and add it again.",
            kind.secret_name(),
            kind.label()
        )
    };
    let out = Command::new(security())
        .args([
            "find-generic-password",
            "-s",
            kind.service(),
            "-a",
            name,
            "-w",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| missing())?;
    let token = String::from_utf8(out.stdout).map_err(|_| missing())?;
    // Checked again because it goes into a tmux command (see `tmux::set_account`) and the item may have been edited.
    if !out.status.success() {
        return Err(missing());
    }
    validate_secret(kind, &token)
        .map(String::from)
        .map_err(|_| missing())
}

/// The Keychain service the backup key is saved under (the app's `backup` module), with the app's identifier as the
/// account, so a dev build keeps a key of its own.
const BACKUP_SERVICE: &str = "dev.harness.backup";

/// Saves `key`, the backup key, in the Keychain, replacing any saved before. It goes to `security` on stdin, never on a
/// command line; `key` must hold no double quote or backslash, as the line quotes it.
pub fn save_backup_key(key: &str) -> Result<(), String> {
    if key.is_empty() || key.contains(['"', '\\', '\n']) {
        return Err("The backup key has characters the Keychain line cannot hold.".into());
    }
    // `-i` reads commands from stdin. Output is dropped: an error from `security` could quote the line.
    let mut child = Command::new(security())
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not run {}: {e}", security()))?;
    let line = format!(
        "add-generic-password -U -s \"{BACKUP_SERVICE}\" -a \"{}\" -w \"{key}\"\n",
        crate::identifier()
    );
    let written = child.stdin.take().map(|mut s| s.write_all(line.as_bytes()));
    let ok = child.wait().map(|s| s.success()).unwrap_or(false);
    if !ok || !matches!(written, Some(Ok(()))) {
        return Err("The Keychain did not save the backup key.".into());
    }
    Ok(())
}

/// The backup key saved in the Keychain; None when there is none.
pub fn backup_key() -> Result<Option<String>, String> {
    let out = Command::new(security())
        .args([
            "find-generic-password",
            "-s",
            BACKUP_SERVICE,
            "-a",
            crate::identifier(),
            "-w",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run {}: {e}", security()))?;
    // 44: no such item.
    if out.status.code() == Some(44) {
        return Ok(None);
    }
    if !out.status.success() {
        return Err("The Keychain did not give the backup key.".into());
    }
    let key =
        String::from_utf8(out.stdout).map_err(|_| "The backup key in the Keychain is not text.")?;
    Ok(Some(key.trim_end_matches('\n').to_string()).filter(|k| !k.is_empty()))
}
