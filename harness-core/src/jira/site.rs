//! The address of a Jira site and of its issues.

/// The domains Jira Cloud sites are under. A token is sent to no other.
const DOMAINS: [&str; 2] = [".atlassian.net", ".jira.com"];

/// The site `typed` names, as `https://acme.atlassian.net`: from that, from any page's address on it, or from `acme`
/// alone. An error for a site that is not on Jira Cloud.
pub(super) fn site_address(typed: &str) -> Result<String, String> {
    let typed = typed.trim().to_lowercase();
    let after_scheme = typed
        .strip_prefix("https://")
        .or_else(|| typed.strip_prefix("http://"))
        .unwrap_or(&typed);
    let host = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    let host = if host.contains('.') {
        host.to_string()
    } else {
        format!("{host}{}", DOMAINS[0])
    };
    let name = DOMAINS
        .iter()
        .find_map(|d| host.strip_suffix(d))
        .unwrap_or_default();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Enter the address of a Jira Cloud site, such as acme.atlassian.net.".into());
    }
    Ok(format!("https://{host}"))
}

/// The address of issue `key` on `site`, which also names the issue in the database.
pub fn issue_url(site: &str, key: &str) -> String {
    format!("{site}/browse/{key}")
}

/// The key in `url` when it is the address of an issue on `site`; an error otherwise, as when the user has since
/// connected another site.
pub fn issue_key<'a>(site: &str, url: &'a str) -> Result<&'a str, String> {
    url.strip_prefix(site)
        .and_then(|rest| rest.strip_prefix("/browse/"))
        .filter(|key| is_issue_key(key))
        .ok_or_else(|| {
            format!("{url} is not an issue on {site}, the Jira site Harness is connected to.")
        })
}

/// Whether `key` can be an issue's key, such as `ABC-12`: safe to put in a search.
pub(super) fn is_issue_key(key: &str) -> bool {
    key.split_once('-')
        .is_some_and(|(code, n)| is_project_code(code) && is_number(n))
}

fn is_number(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// Whether `code` can be a Jira project's key, such as `ABC`: safe to put in a search.
pub fn is_project_code(code: &str) -> bool {
    code.starts_with(|c: char| c.is_ascii_uppercase())
        && code
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}
