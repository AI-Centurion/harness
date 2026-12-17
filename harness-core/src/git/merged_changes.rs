//! The pull requests merged into a repository, with the day each merged and the lines it changed, for the global
//! metrics (global_metrics.rs).

use super::*;

/// A merged pull request: its address, which tells one repository's from another's, the UTC day it merged
/// (`YYYY-MM-DD`), and its lines added plus lines deleted.
#[derive(Debug, PartialEq, Clone)]
pub struct MergedChange {
    pub url: String,
    pub day: String,
    pub lines: i64,
}

/// The pull requests merged into the GitHub repository of the folder `cwd`.
/// shortcut: only the newest 1000 are read; raise `--limit` once a repository has merged more and the chart's
/// first days go missing.
pub fn merged_changes(cwd: &Path) -> Result<Vec<MergedChange>, String> {
    let out = run("gh", cwd, &["pr", "list", "--state", "merged", "--limit", "1000", "--json", "url,mergedAt,additions,deletions"])?;
    parse_merged_changes(&out)
}

/// `gh pr list`'s JSON as merged changes; one without a merge time is left out.
pub(super) fn parse_merged_changes(json: &str) -> Result<Vec<MergedChange>, String> {
    let prs: Vec<Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(prs
        .iter()
        .filter_map(|pr| {
            let day = pr["mergedAt"].as_str()?.get(..10)?.to_string();
            let lines = pr["additions"].as_i64().unwrap_or(0) + pr["deletions"].as_i64().unwrap_or(0);
            Some(MergedChange { url: pr["url"].as_str()?.to_string(), day, lines })
        })
        .collect())
}
