//! What a sign-in window hands the helper once the user has signed in: the website's cookies, or a token its page keeps.

use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::time::Duration;

use serde_json::{json, Value};
use tauri::webview::Cookie;
use tauri::WebviewWindow;

/// A cookie's name and the site it belongs to.
pub type CookieName = (&'static str, &'static str);

/// What the helper is handed once the user has signed in.
pub enum Handover {
    /// The website's cookies: all the needed ones, and those of the optional ones the account has.
    Cookies { needed: &'static [CookieName], optional: &'static [CookieName] },
    /// A token the page keeps, which `script` gives as a string once the user has signed in, and as null before.
    PageToken { script: &'static str },
}

impl Handover {
    /// What the sign_in command carries, `cookies` or `token`, or None while the page does not have it yet.
    pub fn collect(&self, window: &WebviewWindow) -> Result<Option<Value>, String> {
        Ok(match self {
            Handover::Cookies { needed, optional } => pick_cookies(needed, optional, &window.cookies().map_err(|e| e.to_string())?).map(|cookies| json!({ "cookies": cookies })),
            Handover::PageToken { script } => read_token(window, script).map(|token| json!({ "token": token })),
        })
    }
}

/// The cookies the helper wants, or None while a needed one is missing.
fn pick_cookies(needed: &[CookieName], optional: &[CookieName], all: &[Cookie]) -> Option<HashMap<String, String>> {
    let value = |(name, site): &CookieName| {
        let cookie = all.iter().find(|c| c.name() == *name && c.domain().is_some_and(|d| d.trim_start_matches('.') == *site))?;
        Some((name.to_string(), cookie.value().to_string()))
    };
    let mut picked = needed.iter().map(value).collect::<Option<HashMap<_, _>>>()?;
    picked.extend(optional.iter().filter_map(value));
    Some(picked)
}

/// The token `script` reads on the window's page, or None while the page has none. A failure to read is None too, and
/// the wait goes on: the page may still be loading.
fn read_token(window: &WebviewWindow, script: &str) -> Option<String> {
    let (result, received) = channel();
    window.eval_with_callback(script, move |r| drop(result.send(r))).ok()?;
    token_in(&received.recv_timeout(Duration::from_secs(5)).ok()?)
}

/// The token in a script's result, which comes as JSON: a non-empty string, else None.
fn token_in(result: &str) -> Option<String> {
    match serde_json::from_str(result) {
        Ok(Value::String(token)) if !token.trim().is_empty() => Some(token),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEEDED: &[CookieName] = &[("session", "chat.test"), ("user", "chat.test")];
    const OPTIONAL: &[CookieName] = &[("device", "chat.test")];

    fn pick(all: &[Cookie]) -> Option<HashMap<String, String>> {
        pick_cookies(NEEDED, OPTIONAL, all)
    }

    fn cookie(name: &'static str, value: &'static str, site: &'static str) -> Cookie<'static> {
        Cookie::build((name, value)).domain(site).build()
    }

    #[test]
    fn nothing_is_picked_while_a_needed_cookie_is_missing_or_another_sites() {
        assert_eq!(pick(&[cookie("session", "s", ".chat.test")]), None);
        assert_eq!(pick(&[cookie("session", "s", "chat.test"), cookie("user", "u", "other.test")]), None);
    }

    #[test]
    fn the_needed_cookies_are_picked_with_the_optional_ones_there_are_and_no_others() {
        let needed = [cookie("session", "s", ".chat.test"), cookie("user", "u", "chat.test"), cookie("advert", "a", "chat.test")];
        let picked = |all: &[(&str, &str)]| Some(all.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect());
        assert_eq!(pick(&needed), picked(&[("session", "s"), ("user", "u")]));
        let with_device: Vec<_> = needed.into_iter().chain([cookie("device", "d", "chat.test")]).collect();
        assert_eq!(pick(&with_device), picked(&[("session", "s"), ("user", "u"), ("device", "d")]));
    }

    #[test]
    fn only_a_string_the_page_gives_is_a_token() {
        assert_eq!(token_in(r#""made-up.token""#), Some("made-up.token".into()));
        for nothing in ["null", r#""""#, "  ", "{}", "not JSON"] {
            assert_eq!(token_in(nothing), None, "{nothing}");
        }
    }
}
