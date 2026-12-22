//! Suggesting and ranking repositories by name.

use super::*;

/// `owner/name` of every GitHub repository the signed-in `gh` user owns, then of each of their
/// organisations. An organisation whose list fails (SSO not authorised, say) is skipped.
///
/// shortcut: at most 200 repositories per owner, fetched one owner after another, once each time the
/// dialog opens; page through them or cache the list if someone has more or it gets slow.
pub fn repo_suggestions(home: &Path) -> Result<Vec<String>, String> {
    let list = |owner: Option<&str>| {
        let mut args = vec!["repo", "list"];
        args.extend(owner);
        args.extend([
            "--limit",
            "200",
            "--json",
            "nameWithOwner",
            "--jq",
            ".[].nameWithOwner",
        ]);
        run("gh", home, &args)
    };
    let mut out = list(None)?;
    for org in run("gh", home, &["org", "list"])?
        .lines()
        .filter(|l| !l.is_empty())
    {
        out += &list(Some(org)).unwrap_or_default();
    }
    Ok(out.lines().map(String::from).collect())
}

/// Restricted edit distance: insertions, deletions, substitutions and swaps of neighbours.
pub(super) fn edit_distance(a: &[char], b: &[char]) -> usize {
    let mut d: Vec<Vec<usize>> = (0..=a.len())
        .map(|i| {
            (0..=b.len())
                .map(|j| {
                    if i == 0 {
                        j
                    } else if j == 0 {
                        i
                    } else {
                        0
                    }
                })
                .collect()
        })
        .collect();
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

/// How many typos a query of `len` letters may hold and still match: none under 3 letters, one under 5, two from 5.
pub(super) fn count_allowed_typos(len: usize) -> usize {
    match len {
        0..3 => 0,
        3..5 => 1,
        _ => 2,
    }
}

/// Whether every letter of `query` appears in `text`, in order, with gaps allowed.
pub(super) fn has_letters_in_order(query: &[char], text: &[char]) -> bool {
    let mut rest = text.iter();
    query.iter().all(|c| rest.any(|t| t == c))
}

/// Whether the start of `text`, cut to the length of `query` or one letter either side, is at most
/// `max_typos` edits from `query`.
pub(super) fn starts_within_typos(query: &[char], text: &[char], max_typos: usize) -> bool {
    let n = query.len();
    [n.saturating_sub(1), n, n + 1]
        .iter()
        .any(|&len| edit_distance(query, &text[..len.min(text.len())]) <= max_typos)
}

/// How well `repo` matches the lowercase `query`, 0 best, or `None` when it does not match at all.
pub(super) fn rate_repo(query: &str, repo: &str) -> Option<u8> {
    let full = repo.to_lowercase();
    let name = full.split_once('/').map_or(full.as_str(), |(_, n)| n);
    let query_chars: Vec<char> = query.chars().collect();
    let full_chars: Vec<char> = full.chars().collect();
    if name.starts_with(query) {
        return Some(0);
    }
    if full.contains(query) {
        return Some(1);
    }
    if has_letters_in_order(&query_chars, &full_chars) {
        return Some(2);
    }
    let max_typos = count_allowed_typos(query_chars.len());
    let name_chars: Vec<char> = name.chars().collect();
    let starts_near = |text: &[char]| starts_within_typos(&query_chars, text, max_typos);
    (max_typos > 0 && (starts_near(&full_chars) || starts_near(&name_chars))).then_some(3)
}

/// The repositories in `repos` that match `query`, best first, ignoring case: the name starts with the
/// query; owner/name contains it; its letters appear in order with gaps; or owner/name or the name
/// starts within a few typos of it (see `count_allowed_typos`). Ties keep the order of `repos`.
pub fn rank_repos(query: &str, repos: Vec<String>) -> Vec<String> {
    let query = query.to_lowercase();
    let mut ranked: Vec<(u8, String)> = repos
        .into_iter()
        .filter_map(|repo| Some((rate_repo(&query, &repo)?, repo)))
        .collect();
    // Stable, so ties keep the input order.
    ranked.sort_by_key(|(tier, _)| *tier);
    ranked.into_iter().map(|(_, repo)| repo).collect()
}
