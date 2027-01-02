//! Instagram's direct messages, as a browser signed in to the user's account, through the helper in `message-bridges/`.

use tauri::Url;

use super::helper::Service;
use super::helper_build::HelperSource;
use super::sign_in_window::{Handover, SignInWindow};

pub const INSTAGRAM: Service = Service { id: "instagram", name: "Instagram", source: HelperSource::GoModule("message-bridges"), arguments: &["instagram"], link_argument: Some("link"), environment: None };

pub static SIGN_IN: SignInWindow = SignInWindow {
    label: "instagram-sign-in",
    title: "Sign in to Instagram",
    page: "https://www.instagram.com/accounts/login/",
    is_signed_in,
    handover: Handover::Cookies {
        needed: &[("sessionid", "instagram.com"), ("csrftoken", "instagram.com"), ("ds_user_id", "instagram.com")],
        optional: &[("rur", "instagram.com"), ("shbid", "instagram.com"), ("shbts", "instagram.com"), ("mid", "instagram.com"), ("ig_did", "instagram.com")],
    },
    run_check: None,
};

/// The home page, the messages, or the offer to save the sign-in. Instagram's checks that it is the user have pages of
/// their own, where some of the cookies are set already.
fn is_signed_in(url: &Url) -> bool {
    let path = url.path();
    url.host_str() == Some("www.instagram.com") && (path == "/" || path.starts_with("/direct/") || path == "/accounts/onetap/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_pages_after_the_sign_in_count_as_signed_in() {
        let at = |url: &str| is_signed_in(&url.parse().unwrap());
        for page in ["https://www.instagram.com/", "https://www.instagram.com/direct/inbox/", "https://www.instagram.com/accounts/onetap/?next=%2F"] {
            assert!(at(page), "{page}");
        }
        for page in ["https://www.instagram.com/accounts/login/", "https://www.instagram.com/challenge/", "https://www.instagram.com/auth_platform/codeentry/", "https://www.facebook.com/"] {
            assert!(!at(page), "{page}");
        }
    }
}
