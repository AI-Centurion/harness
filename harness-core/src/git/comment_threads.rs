//! The GitHub issues and pull requests that involve the user `gh` is signed in as, with their comments, for the comment
//! threads (db/comment_threads.rs), and posting a comment as that user.

use super::*;
use crate::db::{comment_time, FoundItem, ThreadComment, GITHUB};

/// GitHub's searches for what involves the user: `involves` covers what they opened, are assigned to, are mentioned in
/// or commented on; the other two, the pull requests they reviewed or are asked to review.
const SEARCHES: [&str; 3] = ["involves:@me", "reviewed-by:@me", "review-requested:@me"];

/// How long before `since` a search still looks, as GitHub's search index lags behind.
const SEARCH_LAG: chrono::TimeDelta = chrono::TimeDelta::minutes(10);

/// The issues and pull requests of `repos` (`owner/name`, lowercase) updated since `since` (UTC, as db.rs's `NOW`) that
/// involve the user, each once with every comment on it, bots' left out. `gh` runs in `cwd`, with the account signed in
/// there.
pub fn involved_items(cwd: &Path, repos: &HashSet<String>, since: &str) -> Result<Vec<FoundItem>, String> {
    items_involving(cwd, repos, since, &viewer(cwd)?)
}

/// `involved_items` for the user with login `me`.
pub(super) fn items_involving(cwd: &Path, repos: &HashSet<String>, since: &str, me: &str) -> Result<Vec<FoundItem>, String> {
    let from = chrono::DateTime::parse_from_rfc3339(since).map_err(|e| format!("{since} is not a time: {e}"))? - SEARCH_LAG;
    let mut found: Vec<FoundItem> = vec![];
    for search in SEARCHES {
        let query = format!("{search} updated:>={}", from.to_utc().format("%Y-%m-%dT%H:%M:%SZ"));
        for hit in api_lines(cwd, &["-X", "GET", "search/issues", "-f", &format!("q={query}"), "-f", "per_page=100", "--paginate", "--jq", ".items[]"])? {
            let Some(item) = item_of(&hit).filter(|i| repos.contains(&i.place.to_lowercase())) else { continue };
            if found.iter().any(|f| f.place == item.place && f.item == item.item) {
                continue;
            }
            let comments = item_comments(cwd, &item.place, &item.item, &item.kind, me)?;
            found.push(FoundItem { comments, ..item });
        }
    }
    Ok(found)
}

/// A search hit as an item without its comments; None when it names no repository.
fn item_of(hit: &Value) -> Option<FoundItem> {
    let place = hit["repository_url"].as_str()?.split("/repos/").nth(1)?.to_string();
    let kind = if hit["pull_request"].is_object() { "pull_request" } else { "issue" };
    Some(FoundItem {
        source: GITHUB.into(),
        place,
        item: hit["number"].as_u64()?.to_string(),
        kind: kind.into(),
        title: text(&hit["title"]),
        url: text(&hit["html_url"]),
        comments: vec![],
    })
}

/// Every comment on issue or pull request `number` of `repo`, bots' left out, read now; `kind` is `issue` or `pull_request`.
pub fn thread_comments(cwd: &Path, repo: &str, number: &str, kind: &str) -> Result<Vec<ThreadComment>, String> {
    item_comments(cwd, repo, number, kind, &viewer(cwd)?)
}

/// Every comment on `number` of `repo`, oldest first: its conversation's and, on a pull request, its review summaries and
/// the comments on its lines. `me`: the user's login.
pub(super) fn item_comments(cwd: &Path, repo: &str, number: &str, kind: &str, me: &str) -> Result<Vec<ThreadComment>, String> {
    let read = |path: String| api_lines(cwd, &[&path, "--paginate", "--jq", ".[]"]);
    let mut comments = comments_of("c", &read(format!("repos/{repo}/issues/{number}/comments"))?, me);
    if kind == "pull_request" {
        comments.extend(comments_of("r", &read(format!("repos/{repo}/pulls/{number}/reviews"))?, me));
        comments.extend(comments_of("l", &read(format!("repos/{repo}/pulls/{number}/comments"))?, me));
    }
    comments.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    Ok(comments)
}

/// GitHub's comments, reviews or line comments `raw` as thread comments, their ids starting with `prefix` so the three
/// kinds never share one, those of bots and the reviews with nothing to read left out. `me`: the user's login.
pub(super) fn comments_of(prefix: &str, raw: &[Value], me: &str) -> Vec<ThreadComment> {
    raw.iter()
        .filter(|c| c["user"]["type"] != "Bot")
        .filter_map(|c| {
            let body = comment_body(c);
            let created = c["created_at"].as_str().or(c["submitted_at"].as_str())?;
            (!body.is_empty()).then(|| ThreadComment {
                id: format!("{prefix}{}", c["id"]),
                author: text(&c["user"]["login"]),
                mine: c["user"]["login"].as_str().is_some_and(|l| l.eq_ignore_ascii_case(me)),
                body,
                url: text(&c["html_url"]),
                created_at: comment_time(created),
            })
        })
        .collect()
}

/// What a comment says: its text, after the file it is on for a line comment; a review without text says what it
/// decided, and one that only holds line comments says nothing.
fn comment_body(c: &Value) -> String {
    let body = text(&c["body"]).trim().to_string();
    let decision = match c["state"].as_str() {
        Some("APPROVED") => "Approved.",
        Some("CHANGES_REQUESTED") => "Requested changes.",
        _ => "",
    };
    match c["path"].as_str() {
        Some(path) if !body.is_empty() => format!("`{path}`:\n\n{body}"),
        _ if body.is_empty() => decision.into(),
        _ => body,
    }
}

/// Posts `body` as a comment on issue or pull request `number` of `repo`, as the user `gh` is signed in as in `cwd`.
pub fn post_comment(cwd: &Path, repo: &str, number: &str, body: &str) -> Result<(), String> {
    if body.trim().is_empty() {
        return Err("The comment is empty.".into());
    }
    run("gh", cwd, &["api", "-X", "POST", &format!("repos/{repo}/issues/{number}/comments"), "-f", &format!("body={body}")]).map(drop)
}

/// What `gh api` answers to `args`, one JSON value per line (its `--jq` output).
fn api_lines(cwd: &Path, args: &[&str]) -> Result<Vec<Value>, String> {
    let out = run("gh", cwd, &[&["api"], args].concat())?;
    out.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).map_err(|e| e.to_string())).collect()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}
