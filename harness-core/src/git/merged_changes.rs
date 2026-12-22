//! The pull requests merged into a GitHub repository on given days, with when each merged and the lines it changed,
//! for the merged pull request sync (merged_sync.rs).

use super::*;

/// The most results one GitHub search gives, however many pages are asked for.
pub const SEARCH_CAP: usize = 1000;

/// A merged pull request: its address, which tells one repository's from another's, when it merged (UTC, as GitHub
/// gives it), and its lines added plus lines deleted.
#[derive(Debug, PartialEq, Clone)]
pub struct MergedChange {
    pub url: String,
    pub merged_at: String,
    pub lines: i64,
}

/// The pull requests merged into GitHub repository `repo` (`owner/name`) on `days` (consecutive UTC days, `YYYY-MM-DD`),
/// asked from folder `cwd`, a clone of it.
pub fn merged_changes(
    cwd: &Path,
    repo: &str,
    days: &[String],
) -> Result<Vec<MergedChange>, String> {
    merged_on_days(days, &|from, to| {
        let search = format!("merged:{from}..{to}");
        let limit = SEARCH_CAP.to_string();
        let out = run(
            "gh",
            cwd,
            &[
                "pr",
                "list",
                "--repo",
                repo,
                "--state",
                "merged",
                "--search",
                &search,
                "--limit",
                &limit,
                "--json",
                "url,mergedAt,additions,deletions",
            ],
        )?;
        parse_merged_changes(&out)
    })
}

/// What `search` (first day, last day) finds on `days`; a span whose answer reaches `SEARCH_CAP` is asked again in two
/// halves, as the search left some out. A single day with more than `SEARCH_CAP` keeps only the first `SEARCH_CAP`.
pub(super) fn merged_on_days(
    days: &[String],
    search: &dyn Fn(&str, &str) -> Result<Vec<MergedChange>, String>,
) -> Result<Vec<MergedChange>, String> {
    let (Some(first), Some(last)) = (days.first(), days.last()) else {
        return Ok(vec![]);
    };
    let found = search(first, last)?;
    if found.len() < SEARCH_CAP || days.len() == 1 {
        return Ok(found);
    }
    let (early, late) = days.split_at(days.len() / 2);
    let mut all = merged_on_days(early, search)?;
    all.extend(merged_on_days(late, search)?);
    Ok(all)
}

/// `gh pr list`'s JSON as merged changes; one without a merge time is left out.
pub(super) fn parse_merged_changes(json: &str) -> Result<Vec<MergedChange>, String> {
    let prs: Vec<Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(prs
        .iter()
        .filter_map(|pr| {
            let merged_at = pr["mergedAt"]
                .as_str()
                .filter(|t| t.len() >= 10)?
                .to_string();
            let lines =
                pr["additions"].as_i64().unwrap_or(0) + pr["deletions"].as_i64().unwrap_or(0);
            Some(MergedChange {
                url: pr["url"].as_str()?.to_string(),
                merged_at,
                lines,
            })
        })
        .collect())
}
