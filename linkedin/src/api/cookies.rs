//! The session's cookies: `li_at`, the session itself, and `JSESSIONID`, which LinkedIn also wants as the csrf-token
//! header. LinkedIn may replace them in any answer.

use std::collections::BTreeMap;

pub const SESSION: &str = "li_at";
pub const CSRF: &str = "JSESSIONID";

/// The Cookie header.
pub fn cookie_header(cookies: &BTreeMap<String, String>) -> String {
    cookies
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The csrf-token header: JSESSIONID's value without the quotes the cookie has.
pub fn csrf_token(cookies: &BTreeMap<String, String>) -> String {
    cookies
        .get(CSRF)
        .map(|v| v.trim_matches('"').to_string())
        .unwrap_or_default()
}

/// The name and value a Set-Cookie header sets.
fn name_and_value(set_cookie: &str) -> Option<(&str, &str)> {
    let pair = set_cookie.split(';').next()?;
    let (name, value) = pair.split_once('=')?;
    Some((name.trim(), value.trim()))
}

/// Whether a Set-Cookie header deletes the session cookie.
pub fn ends_session(set_cookie: &str) -> bool {
    let removed =
        set_cookie.to_ascii_lowercase().contains("max-age=0") || set_cookie.contains("1970");
    name_and_value(set_cookie).is_some_and(|(name, value)| {
        name == SESSION && (removed || value == "delete me" || value.is_empty())
    })
}

/// Takes in the session cookies an answer replaced; says whether any changed.
pub fn take_replaced(cookies: &mut BTreeMap<String, String>, set_cookies: &[&str]) -> bool {
    let mut changed = false;
    for header in set_cookies.iter().filter(|h| !ends_session(h)) {
        let replacing = name_and_value(header).filter(|(name, value)| {
            [SESSION, CSRF].contains(name)
                && !value.is_empty()
                && cookies.get(*name).map(String::as_str) != Some(value)
        });
        if let Some((name, value)) = replacing {
            cookies.insert(name.to_string(), value.to_string());
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_csrf_token_is_jsessionid_without_its_quotes() {
        let cookies = BTreeMap::from([
            (CSRF.to_string(), "\"ajax:123\"".to_string()),
            (SESSION.to_string(), "AQE".to_string()),
        ]);
        assert_eq!(csrf_token(&cookies), "ajax:123");
        assert_eq!(
            cookie_header(&cookies),
            "JSESSIONID=\"ajax:123\"; li_at=AQE"
        );
    }

    #[test]
    fn only_the_session_cookies_are_replaced() {
        let mut cookies = BTreeMap::from([(SESSION.to_string(), "old".to_string())]);
        assert!(take_replaced(
            &mut cookies,
            &["li_at=new; Path=/; Secure", "lang=v=2; Path=/"]
        ));
        assert!(!take_replaced(&mut cookies, &["li_at=new; Path=/"]));
        assert_eq!(
            cookies,
            BTreeMap::from([(SESSION.to_string(), "new".to_string())])
        );
    }
}
