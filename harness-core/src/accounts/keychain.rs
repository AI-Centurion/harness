//! The macOS Keychain, through `/usr/bin/security`: saving, reading and deleting an account's secret.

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

/// Saves `value` in the Keychain as the item of `account` under `service`, replacing any saved before; `secret_name` is
/// what an error calls it. The value goes to `security` on stdin, never on a command line. The caller has checked that
/// neither it nor the account holds a double quote, backslash or line break, as the line quotes both.
pub(super) fn save_item(service: &str, account: &str, secret_name: &str, value: &str) -> Result<(), String> {
    // `-i` reads commands from stdin. Output is dropped: an error from `security` could quote the line.
    let mut child = Command::new(security())
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not run {}: {e}", security()))?;
    let line = format!("add-generic-password -U -s \"{service}\" -a \"{account}\" -w \"{value}\"\n");
    let written = child.stdin.take().map(|mut s| s.write_all(line.as_bytes()));
    let ok = child.wait().map(|s| s.success()).unwrap_or(false);
    if !ok || !matches!(written, Some(Ok(()))) {
        return Err(format!("The Keychain did not save the {secret_name}."));
    }
    Ok(())
}

/// Whether the Keychain holds an item of `account` under `service`. It does not read the secret, so macOS asks the user
/// nothing.
pub(super) fn item_exists(service: &str, account: &str, secret_name: &str) -> Result<bool, String> {
    let status = Command::new(security())
        .args(["find-generic-password", "-s", service, "-a", account])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("Could not run {}: {e}", security()))?;
    match status.code() {
        Some(0) => Ok(true),
        // 44: no such item.
        Some(44) => Ok(false),
        _ => Err(format!("The Keychain did not say whether it holds the {secret_name}.")),
    }
}

/// Deletes account `name`'s secret from the Keychain. A secret already gone counts as deleted.
pub(super) fn delete_secret(name: &str, kind: Kind) -> Result<(), String> {
    delete_item(kind.service(), name, kind.secret_name())
}

/// Deletes the Keychain item of `account` under `service`; `secret_name` is what an error calls it.
fn delete_item(service: &str, account: &str, secret_name: &str) -> Result<(), String> {
    let out = Command::new(security())
        .args(["delete-generic-password", "-s", service, "-a", account])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run {}: {e}", security()))?;
    // 44: no such item, which is the state wanted.
    if !out.status.success() && out.status.code() != Some(44) {
        return Err(format!("The Keychain did not delete the {secret_name}."));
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
        .args(["find-generic-password", "-s", kind.service(), "-a", name, "-w"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| missing())?;
    let token = String::from_utf8(out.stdout).map_err(|_| missing())?;
    // Checked again because it goes into a tmux command (see `tmux::set_account`) and the item may have been edited.
    if !out.status.success() {
        return Err(missing());
    }
    validate_secret(kind, &token).map(String::from).map_err(|_| missing())
}

/// A secret Harness keeps one of in the Keychain, with the app's identifier as the account, so a dev build keeps its own.
struct AppSecret {
    service: &'static str,
    /// What errors call it.
    name: &'static str,
}

/// The app's `backup` module encrypts backups with it.
const BACKUP_KEY: AppSecret = AppSecret {
    service: "dev.harness.backup",
    name: "backup key",
};
/// The API token `jira.rs` signs in to Jira with.
const JIRA_TOKEN: AppSecret = AppSecret {
    service: "dev.harness.jira",
    name: "Jira API token",
};

/// The private key of the GitHub App that GitHub runs get their access from (src-tauri github_actions/app.rs).
const GITHUB_APP_KEY: AppSecret = AppSecret {
    service: "dev.harness.github-app",
    name: "GitHub App private key",
};

impl AppSecret {
    /// Saves `value`, replacing any saved before (see `save_item`).
    fn save(&self, value: &str) -> Result<(), String> {
        if value.is_empty() || value.contains(['"', '\\', '\n']) {
            return Err(format!(
                "The {} has characters the Keychain line cannot hold.",
                self.name
            ));
        }
        save_item(self.service, crate::identifier(), self.name, value)
    }

    /// The saved value; None when there is none.
    fn read(&self) -> Result<Option<String>, String> {
        let out = Command::new(security())
            .args([
                "find-generic-password",
                "-s",
                self.service,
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
            return Err(format!("The Keychain did not give the {}.", self.name));
        }
        let value = String::from_utf8(out.stdout)
            .map_err(|_| format!("The {} in the Keychain is not text.", self.name))?;
        Ok(Some(value.trim_end_matches('\n').to_string()).filter(|v| !v.is_empty()))
    }
}

pub fn save_backup_key(key: &str) -> Result<(), String> {
    BACKUP_KEY.save(key)
}

/// The backup key saved in the Keychain; None when there is none.
pub fn backup_key() -> Result<Option<String>, String> {
    BACKUP_KEY.read()
}

pub fn save_jira_token(token: &str) -> Result<(), String> {
    JIRA_TOKEN.save(token)
}

/// The Jira API token saved in the Keychain; None when there is none.
pub fn jira_token() -> Result<Option<String>, String> {
    JIRA_TOKEN.read()
}

/// Deletes the saved Jira API token. One already gone counts as deleted.
pub fn delete_jira_token() -> Result<(), String> {
    delete_item(JIRA_TOKEN.service, crate::identifier(), JIRA_TOKEN.name)
}

pub fn save_github_app_key(key: &str) -> Result<(), String> {
    GITHUB_APP_KEY.save(key)
}

/// The GitHub App private key saved in the Keychain; None when there is none.
pub fn github_app_key() -> Result<Option<String>, String> {
    GITHUB_APP_KEY.read()
}

/// Deletes the saved GitHub App private key. One already gone counts as deleted.
pub fn delete_github_app_key() -> Result<(), String> {
    delete_item(GITHUB_APP_KEY.service, crate::identifier(), GITHUB_APP_KEY.name)
}
