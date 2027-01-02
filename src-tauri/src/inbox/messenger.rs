//! Facebook Messenger's chats of a personal account, as a browser signed in to facebook.com.
//!
//! Its helper is not built yet: no library without GPL or AGPL code reaches Messenger, and the user decides whether
//! `message-bridges/` (AGPL, already Instagram's helper) takes Messenger on. Until then the helper refuses `messenger`.

use tauri::Url;

use super::helper::Service;
use super::helper_build::HelperSource;
use super::sign_in_window::SignInWindow;

pub const MESSENGER: Service = Service { id: "messenger", name: "Messenger", source: HelperSource::GoModule("message-bridges"), arguments: &["messenger"], link_argument: Some("link") };

pub static SIGN_IN: SignInWindow = SignInWindow {
    label: "messenger-sign-in",
    title: "Sign in to Facebook",
    page: "https://www.facebook.com/login/",
    is_signed_in,
    needed_cookies: &[("c_user", "facebook.com"), ("xs", "facebook.com"), ("datr", "facebook.com")],
    optional_cookies: &[("fr", "facebook.com"), ("sb", "facebook.com")],
    run_check: None,
};

/// The news feed or the messages. Facebook's login, two-factor and checkpoint pages have paths of their own, and some of
/// the cookies are set already while they show.
fn is_signed_in(url: &Url) -> bool {
    let path = url.path();
    url.host_str() == Some("www.facebook.com") && (path == "/" || path.starts_with("/messages/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_pages_after_the_sign_in_count_as_signed_in() {
        let at = |url: &str| is_signed_in(&url.parse().unwrap());
        for page in ["https://www.facebook.com/", "https://www.facebook.com/?sk=welcome", "https://www.facebook.com/messages/t/100000000000001/"] {
            assert!(at(page), "{page}");
        }
        let not_yet = [
            "https://www.facebook.com/login/",
            "https://www.facebook.com/login.php?next=%2F",
            "https://www.facebook.com/two_step_verification/two_factor/",
            "https://www.facebook.com/checkpoint/?next",
            "https://www.facebook.com/auth_platform/codesubmit/",
            "https://www.messenger.com/",
            "https://www.instagram.com/",
        ];
        for page in not_yet {
            assert!(!at(page), "{page}");
        }
    }
}
