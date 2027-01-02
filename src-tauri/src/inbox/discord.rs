//! Discord, signed in as the user's own personal account, through the helper in `discord/` (Rust, a small client over
//! Discord's REST API and gateway). The user signs in on Discord's own page; once it shows their messages, the token the
//! page keeps goes to the helper, which saves it in its folder. Discord forbids other programs on a personal account and
//! may close it; the settings page says so before the user connects.

use tauri::Url;

use super::helper::Service;
use super::helper_build::HelperSource;
use super::sign_in_window::{Handover, SignInWindow};

pub const DISCORD: Service = Service {
    id: "discord",
    name: "Discord",
    source: HelperSource::CargoPackage("harness-discord"),
    arguments: &[],
    link_argument: Some("link"),
    environment: None,
};

pub static SIGN_IN: SignInWindow = SignInWindow {
    label: "discord-sign-in",
    title: "Sign in to Discord",
    page: "https://discord.com/login",
    is_signed_in,
    handover: Handover::PageToken { script: include_str!("discord/read_token.js") },
    run_check: None,
};

/// The app's pages, which show only once the user has signed in: after any two-factor code or captcha, which Discord
/// asks for on the login page itself.
fn is_signed_in(url: &Url) -> bool {
    let path = url.path();
    url.host_str() == Some("discord.com") && (path.starts_with("/channels/") || path == "/app")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_apps_pages_count_as_signed_in() {
        let at = |url: &str| is_signed_in(&url.parse().unwrap());
        for page in ["https://discord.com/channels/@me", "https://discord.com/channels/5000/5001", "https://discord.com/app"] {
            assert!(at(page), "{page}");
        }
        for page in ["https://discord.com/login", "https://discord.com/login?redirect_to=%2Fchannels%2F%40me", "https://discord.com/", "https://example.com/channels/@me"] {
            assert!(!at(page), "{page}");
        }
    }
}
