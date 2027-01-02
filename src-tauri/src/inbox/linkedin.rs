//! LinkedIn's messages, as a browser signed in to the user's account, through the helper in `linkedin/`. LinkedIn
//! prohibits software that automates its site, and may restrict the account; the user accepted that.

use tauri::Url;

use super::helper::Service;
use super::helper_build::HelperSource;
use super::sign_in_window::{Handover, SignInWindow};

pub const LINKEDIN: Service = Service { id: "linkedin", name: "LinkedIn", source: HelperSource::CargoPackage("harness-linkedin"), arguments: &["linkedin"], link_argument: Some("link"), environment: None };

pub static SIGN_IN: SignInWindow = SignInWindow {
    label: "linkedin-sign-in",
    title: "Sign in to LinkedIn",
    page: "https://www.linkedin.com/login",
    is_signed_in,
    handover: Handover::Cookies { needed: &[("li_at", "www.linkedin.com"), ("JSESSIONID", "www.linkedin.com")], optional: &[] },
    run_check: None,
};

/// The pages of the sign-in itself, and of LinkedIn's checks that it is the user, such as two-step verification.
const SIGN_IN_PAGES: [&str; 5] = ["/login", "/checkpoint", "/uas/", "/authwall", "/signup"];

/// Any page of LinkedIn's site after the sign-in, such as the feed LinkedIn opens then. Its front page shows while
/// signed out too.
fn is_signed_in(url: &Url) -> bool {
    let path = url.path();
    url.host_str() == Some("www.linkedin.com") && path != "/" && !SIGN_IN_PAGES.iter().any(|page| path.starts_with(page))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_pages_after_the_sign_in_and_its_checks_count_as_signed_in() {
        let at = |url: &str| is_signed_in(&url.parse().unwrap());
        for page in ["https://www.linkedin.com/feed/", "https://www.linkedin.com/messaging/", "https://www.linkedin.com/in/will-hart/"] {
            assert!(at(page), "{page}");
        }
        for page in [
            "https://www.linkedin.com/",
            "https://www.linkedin.com/login",
            "https://www.linkedin.com/checkpoint/challenge/AgF",
            "https://www.linkedin.com/checkpoint/lg/login-submit",
            "https://www.linkedin.com/uas/login-submit",
            "https://www.linkedin.com/authwall?trk=x",
            "https://linkedin.com/feed/",
        ] {
            assert!(!at(page), "{page}");
        }
    }
}
