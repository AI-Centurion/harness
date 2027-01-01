//! Features that are on only for some GitHub users while they are tried out.

use std::process::Command;

/// The GitHub usernames WhatsApp is on for.
const WHATSAPP_USERS: &[&str] = &["codeallthethingz"];

/// Whether WhatsApp is on for the GitHub user `user`.
pub(crate) fn whatsapp_is_on_for(user: &str) -> bool {
    WHATSAPP_USERS.iter().any(|u| u.eq_ignore_ascii_case(user))
}

/// The GitHub username `gh` is signed in as on this Mac, from its saved sign-in, without asking GitHub; empty when it is
/// not signed in.
pub(crate) fn github_username() -> String {
    let saved = Command::new("gh").args(["config", "get", "-h", "github.com", "user"]).output();
    saved.map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatsapp_is_on_for_the_listed_users_only_however_their_name_is_capitalized() {
        assert!(whatsapp_is_on_for("codeallthethingz"));
        assert!(whatsapp_is_on_for("CodeAllTheThingz"));
        for other in ["", "octocat", "codeallthethingz2"] {
            assert!(!whatsapp_is_on_for(other), "{other}");
        }
    }
}
