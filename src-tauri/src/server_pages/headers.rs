//! A server sees requests as if its page were open on its own machine, and its page sees answers as if the server were at
//! the page's address.

use super::*;

/// Headers about one connection, which are not passed on to the next (RFC 9110, 7.6.1).
const ONE_CONNECTION: [&str; 7] = ["connection", "keep-alive", "proxy-authenticate", "proxy-authorization", "proxy-connection", "te", "trailer"];

/// Readies a request's headers for the server at `server`: its page is at `page`, an origin. An origin other than the
/// page's stays, so the server can still refuse other sites.
pub(super) fn to_server(headers: &mut HeaderMap, server: &Address, page: &str) {
    drop_one_connection(headers);
    set(headers, header::HOST, &server.authority());
    if headers.get(header::ORIGIN).is_some_and(|o| o == page) {
        set(headers, header::ORIGIN, &server.origin());
    }
    move_origin(headers, header::REFERER, page, &server.origin());
}

/// Readies an answer's headers for the page at origin `page`.
pub(super) fn to_page(headers: &mut HeaderMap, server: &Address, page: &str) {
    drop_one_connection(headers);
    for name in [header::LOCATION, header::ACCESS_CONTROL_ALLOW_ORIGIN] {
        move_origin(headers, name, &server.origin(), page);
    }
    let cookies: Vec<HeaderValue> = headers.get_all(header::SET_COOKIE).iter().filter_map(|c| HeaderValue::from_str(&own_cookie(c.to_str().ok()?)).ok()).collect();
    headers.remove(header::SET_COOKIE);
    for cookie in cookies {
        headers.append(header::SET_COOKIE, cookie);
    }
}

/// Removes the headers about one connection, and those `Connection` names; an upgrade's stay.
fn drop_one_connection(headers: &mut HeaderMap) {
    let named: Vec<String> = headers.get_all(header::CONNECTION).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')).map(|n| n.trim().to_lowercase()).collect();
    let upgrades = named.iter().any(|n| n == "upgrade");
    for name in named.iter().map(String::as_str).chain(ONE_CONNECTION).filter(|n| *n != "upgrade") {
        headers.remove(name);
    }
    if upgrades {
        headers.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
    } else {
        headers.remove(header::UPGRADE);
    }
}

fn set(headers: &mut HeaderMap, name: header::HeaderName, value: &str) {
    if let Ok(value) = HeaderValue::from_str(value) {
        headers.insert(name, value);
    }
}

/// Replaces origin `from` with `to` in the address header `name` holds.
fn move_origin(headers: &mut HeaderMap, name: header::HeaderName, from: &str, to: &str) {
    let rest = headers.get(&name).and_then(|v| v.to_str().ok()?.strip_prefix(from)).filter(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']));
    if let Some(moved) = rest.map(|rest| format!("{to}{rest}")) {
        set(headers, name, &moved);
    }
}

/// A `Set-Cookie` without its `Domain`, so the browser sends the cookie to this server's name only.
fn own_cookie(cookie: &str) -> String {
    let is_domain = |part: &&str| part.split('=').next().unwrap_or_default().trim().eq_ignore_ascii_case("domain");
    let mut parts = cookie.split(';');
    let first = parts.next().unwrap_or_default();
    std::iter::once(first).chain(parts.filter(|p| !is_domain(p))).collect::<Vec<_>>().join(";")
}
