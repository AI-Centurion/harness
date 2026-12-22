//! Repository names, owners and pull request links.

use super::*;

/// `text` for a URL path: `/` kept between segments, every other byte outside the unreserved set percent-encoded,
/// since git allows `#`, `%` and `?` in a branch name.
pub(super) fn url_path(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The pull request's GitHub page, asked of `gh` rather than taken from the window, so only that is opened.
pub fn pull_request_url(cwd: &Path, number: u32) -> Result<String, String> {
    let url = run(
        "gh",
        cwd,
        &[
            "pr",
            "view",
            &number.to_string(),
            "--json",
            "url",
            "--jq",
            ".url",
        ],
    )?;
    let url = url.trim();
    if !url.starts_with("https://") {
        return Err("This pull request has no web address.".into());
    }
    Ok(url.into())
}

/// The folder name a clone of `repo` gets, if `repo` is `owner/name` or an https, git@ or ssh clone
/// URL. Anything else, including text starting with `-` or holding whitespace, is refused.
pub fn repo_name(repo: &str) -> Result<&str, String> {
    let bad =
        || format!("Enter owner/name or a clone URL (https://, git@ or ssh://), not \"{repo}\".");
    if repo.starts_with('-') || repo.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(bad());
    }
    let name = if ["https://", "git@", "ssh://"]
        .iter()
        .any(|p| repo.starts_with(p))
    {
        let last = repo
            .trim_end_matches('/')
            .rsplit(['/', ':'])
            .next()
            .unwrap_or("");
        last.strip_suffix(".git").unwrap_or(last)
    } else {
        match repo.split_once('/') {
            Some((owner, name)) if name_part(owner) && name_part(name) => name,
            _ => return Err(bad()),
        }
    };
    if name_part(name) {
        Ok(name)
    } else {
        Err(bad())
    }
}

/// Whether `s` can be a GitHub owner or repository name: letters, digits, `.`, `_` and `-`, and not `.` or `..`.
pub(super) fn name_part(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// Whether the `origin` remote of the repository at `cwd` is GitHub's `repo` (`owner/name`, any case),
/// in https, git@ or ssh form, with or without `.git`.
pub fn origin_is(cwd: &Path, repo: &str) -> bool {
    origin_owner_name(cwd).is_some_and(|o| o.eq_ignore_ascii_case(repo))
}

/// `owner/name` of the `origin` remote of the repository at `cwd`; `None` when there is no such remote.
pub fn origin_owner_name(cwd: &Path) -> Option<String> {
    let url = run("git", cwd, &["remote", "get-url", "origin"]).ok()?;
    let o = owner_name(&url);
    o.split_once('/')
        .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty())
        .then_some(o)
}

/// `owner/name` of a GitHub remote URL in https, git@ or ssh form, with or without `.git`.
pub fn owner_name(url: &str) -> String {
    let url = url.trim().trim_end_matches('/');
    let url = url.strip_suffix(".git").unwrap_or(url);
    let mut parts = url.rsplit(['/', ':']);
    let (name, owner) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    format!("{owner}/{name}")
}
