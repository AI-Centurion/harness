//! The headers of every request to the relay, the authorization header, and Google's cookie rotation
//! (PROTOCOL.md 2.2 and 2.3).

use std::collections::BTreeMap;

use sha1::{Digest, Sha1};

/// A public value built into Google's web page, not a secret of any user.
pub const API_KEY: &str = "AIzaSyCA4RsOZUFrm9whhtGosPlJLmVPnfSHKz8";
/// The cookies sign-in needs; a rotation that would lose one is not kept.
pub const NEEDED_COOKIES: [&str; 6] = ["SID", "HSID", "SSID", "APISID", "SAPISID", "OSID"];

/// What the helper says it is: Chrome on an Android tablet, or the browser that answered the bot check.
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserIdentity {
    pub user_agent: String,
    pub sec_ch_ua: String,
    pub sec_ch_ua_mobile: String,
    pub sec_ch_ua_platform: String,
}

impl Default for BrowserIdentity {
    fn default() -> BrowserIdentity {
        BrowserIdentity {
            user_agent: "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/152.0.0.0 Safari/537.36".into(),
            sec_ch_ua: r#""Google Chrome";v="152", "Chromium";v="152", "Not-A.Brand";v="24""#.into(),
            sec_ch_ua_mobile: "?1".into(),
            sec_ch_ua_platform: r#""Android""#.into(),
        }
    }
}

/// What a request to the relay is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RequestKind {
    /// A JSON array body, or another body with this content type.
    Relay(&'static str),
    /// The account configuration page.
    Configuration,
}

/// The headers for a request at `now` (seconds since 1970), with the saved `cookies`.
pub fn headers(
    kind: RequestKind,
    identity: &BrowserIdentity,
    cookies: &BTreeMap<String, String>,
    now: i64,
) -> Vec<(String, String)> {
    let mut headers: Vec<(&str, String)> = vec![
        ("user-agent", identity.user_agent.clone()),
        ("sec-ch-ua", identity.sec_ch_ua.clone()),
        ("sec-ch-ua-mobile", identity.sec_ch_ua_mobile.clone()),
        ("sec-ch-ua-platform", identity.sec_ch_ua_platform.clone()),
        ("x-goog-api-key", API_KEY.into()),
        ("referer", "https://messages.google.com/".into()),
        ("sec-fetch-mode", "cors".into()),
        ("sec-fetch-dest", "empty".into()),
        ("accept", "*/*".into()),
        ("accept-language", "en-US,en;q=0.9".into()),
    ];
    match kind {
        RequestKind::Relay(content_type) => {
            headers.push(("x-user-agent", "grpc-web-javascript/0.1".into()));
            headers.push(("origin", "https://messages.google.com".into()));
            headers.push(("sec-fetch-site", "cross-site".into()));
            headers.push(("content-type", content_type.into()));
        }
        RequestKind::Configuration => headers.push(("sec-fetch-site", "same-origin".into())),
    }
    if !cookies.is_empty() {
        headers.push((
            "cookie",
            cookies
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect::<Vec<_>>()
                .join("; "),
        ));
    }
    if let Some(sapisid) = cookies.get("SAPISID") {
        headers.push(("authorization", authorization(sapisid, now)));
    }
    // A browser without client hints, such as Safari answering the bot check, sends none of them.
    headers
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| (name.to_string(), value))
        .collect()
}

/// `SAPISIDHASH T_H`: proof of knowing SAPISID at time T (seconds since 1970).
pub fn authorization(sapisid: &str, now: i64) -> String {
    let digest = Sha1::digest(format!("{now} {sapisid} https://messages.google.com"));
    format!(
        "SAPISIDHASH {now}_{}",
        digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}

/// Applies a response's `Set-Cookie` values to `cookies`. True when they changed and still hold every needed cookie;
/// otherwise `cookies` stays as it was.
pub fn apply_set_cookies<'a>(
    cookies: &mut BTreeMap<String, String>,
    set_cookies: impl Iterator<Item = &'a str>,
    this_year: i64,
) -> bool {
    let mut updated = cookies.clone();
    for line in set_cookies {
        let mut parts = line.split(';').map(str::trim);
        let Some((name, value)) = parts.next().and_then(|pair| pair.split_once('=')) else {
            continue;
        };
        let expired = parts.any(|attribute| {
            let (key, val) = attribute.split_once('=').unwrap_or((attribute, ""));
            (key.eq_ignore_ascii_case("max-age")
                && val.trim().parse::<i64>().is_ok_and(|age| age < 0))
                || (key.eq_ignore_ascii_case("expires")
                    && year_of(val).is_some_and(|year| year < this_year))
        });
        if expired {
            updated.remove(name);
        } else {
            updated.insert(name.to_string(), value.to_string());
        }
    }
    let keeps_needed = NEEDED_COOKIES
        .iter()
        .all(|name| updated.contains_key(*name) || !cookies.contains_key(*name));
    if updated == *cookies || !keeps_needed {
        return false;
    }
    *cookies = updated;
    true
}

/// The year in an HTTP date such as "Thu, 01 Jan 1970 00:00:00 GMT". Only an expiry in an earlier year counts as
/// past, which is how Google drops a cookie.
fn year_of(date: &str) -> Option<i64> {
    date.split([' ', '-'])
        .find(|word| word.len() == 4 && word.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|year| year.parse().ok())
}
