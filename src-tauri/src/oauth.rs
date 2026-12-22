//! Signing in to a service with OAuth and PKCE, no client secret: the random values (pkce.rs), the localhost listener
//! the service sends the browser back to (callback.rs) and the Keychain the tokens go to (keychain.rs). Slack and
//! Cloudflare use it.

pub mod callback;
pub mod keychain;
pub mod pkce;

use std::collections::HashMap;

/// A consent page's URL: `base` with `params` percent-encoded as its query.
pub fn authorize_url(base: &str, params: &[(&str, &str)]) -> String {
    let query: Vec<String> = params
        .iter()
        .map(|(k, v)| format!("{k}={}", encode(v)))
        .collect();
    format!("{base}?{}", query.join("&"))
}

/// The code in `service`'s answer, once its state is this sign-in's.
pub fn code(service: &str, query: &HashMap<String, String>, state: &str) -> Result<String, String> {
    if query.get("state").map(String::as_str) != Some(state) {
        return Err(format!(
            "{service}'s answer did not belong to this sign-in, so it was ignored. Try again."
        ));
    }
    match (query.get("code"), query.get("error")) {
        (Some(code), _) if !code.is_empty() => Ok(code.clone()),
        (_, Some(e)) if e == "access_denied" => Err(format!(
            "{service} sign-in was cancelled on {service}'s page."
        )),
        (_, Some(e)) => {
            let why = query
                .get("error_description")
                .filter(|d| !d.is_empty())
                .map(|d| format!(" ({d})"))
                .unwrap_or_default();
            Err(format!("{service} did not sign you in: {e}{why}"))
        }
        _ => Err(format!("{service} sent the browser back without a code.")),
    }
}

/// Percent-encodes everything but letters, digits and `-._~`.
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
