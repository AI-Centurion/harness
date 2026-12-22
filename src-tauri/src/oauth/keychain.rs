//! Tokens in the macOS Keychain, through `/usr/bin/security`, with the token on its standard input or output, never on
//! a command line.

use std::io::Write;
use std::process::{Command, Stdio};

const SECURITY: &str = "/usr/bin/security";

/// One service's tokens: `item` is the Keychain service they are saved under, `service` names it in what the user reads.
pub struct Keychain {
    pub item: &'static str,
    pub service: &'static str,
}

impl Keychain {
    /// Saves `token` under `account`. A token holds only letters, digits, `.`, `-`, `_` and `:`, so it cannot break out
    /// of the quotes of the command `security -i` reads.
    pub fn save(&self, account: &str, token: &str) -> Result<(), String> {
        if token.is_empty()
            || !token
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
        {
            return Err(format!(
                "{} sent a token in a form Harness does not expect, so it was not saved.",
                self.service
            ));
        }
        // `-i` reads commands from stdin. Output is dropped: an error from `security` could quote the line.
        let mut child = Command::new(SECURITY)
            .arg("-i")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Could not run {SECURITY}: {e}"))?;
        // -U replaces the token of an earlier sign-in.
        let line = format!(
            "add-generic-password -U -s \"{}\" -a \"{account}\" -w \"{token}\"\n",
            self.item
        );
        let written = child.stdin.take().map(|mut s| s.write_all(line.as_bytes()));
        let ok = child.wait().map(|s| s.success()).unwrap_or(false);
        if !ok || !matches!(written, Some(Ok(()))) {
            return Err(format!(
                "The Keychain did not save the {} token.",
                self.service
            ));
        }
        Ok(())
    }

    /// The token saved under `account`, if there is one.
    pub fn read(&self, account: &str) -> Option<String> {
        let out = Command::new(SECURITY)
            .args([
                "find-generic-password",
                "-s",
                self.item,
                "-a",
                account,
                "-w",
            ])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        let token = String::from_utf8(out.stdout).ok()?.trim().to_string();
        (out.status.success() && !token.is_empty()).then_some(token)
    }

    /// Deletes the token saved under `account`. One already gone counts as deleted.
    pub fn delete(&self, account: &str) -> Result<(), String> {
        let out = Command::new(SECURITY)
            .args(["delete-generic-password", "-s", self.item, "-a", account])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("Could not run {SECURITY}: {e}"))?;
        // 44: no such item, which is the state wanted.
        if !out.status.success() && out.status.code() != Some(44) {
            return Err(format!(
                "The Keychain did not delete the {} token.",
                self.service
            ));
        }
        Ok(())
    }
}
