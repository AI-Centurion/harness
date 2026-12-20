//! The issue the contribute tools build, and what they write from it: its branch, the start comment, the pull
//! request's body and the development app's command.

use super::*;

/// The parts of a FEATURE_REPO issue the contribute tools read.
pub(super) struct Issue {
    pub title: String,
    pub bug: bool,
    /// The bodies of the comments, with their authors' logins.
    comments: Vec<(String, String)>,
}

impl Issue {
    pub fn read(home: &Path, issue: u64) -> Result<Issue, String> {
        let json = gh(home, &["issue", "view", &issue.to_string(), "--repo", FEATURE_REPO, "--json", "title,state,labels,comments"])?;
        let found: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        if found["state"] == "CLOSED" {
            return Err(format!("#{issue} is closed."));
        }
        Ok(Issue::from_json(&found))
    }

    pub fn from_json(found: &Value) -> Issue {
        let list = |key: &str| found[key].as_array().cloned().unwrap_or_default();
        Issue {
            title: found["title"].as_str().unwrap_or_default().to_string(),
            bug: list("labels").iter().any(|l| l["name"] == "bug"),
            comments: list("comments")
                .iter()
                .map(|c| (c["author"]["login"].as_str().unwrap_or_default().to_string(), c["body"].as_str().unwrap_or_default().to_string()))
                .collect(),
        }
    }

    /// Whether `login` already said on the issue that they started it.
    pub fn started_by(&self, login: &str) -> bool {
        self.comments.iter().any(|(by, body)| by == login && body.contains(START_MARKER))
    }
}

/// `feature/<n>-<slug>`, or `bug/<n>-<slug>` for an issue labelled bug; the slug is the title's first words.
pub(super) fn branch_name(issue: &Issue, number: u64) -> String {
    let words = issue.title.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty());
    let slug = words.take(6).map(str::to_ascii_lowercase).collect::<Vec<_>>().join("-");
    let kind = if issue.bug { "bug" } else { "feature" };
    if slug.is_empty() { format!("{kind}/{number}") } else { format!("{kind}/{number}-{slug}") }
}

pub(super) fn started_comment(login: &str) -> String {
    format!("{START_MARKER}\n@{login} started building this in their fork with Harness.")
}

pub(super) fn pr_body(issue: u64) -> String {
    format!("Built with Harness in a fork.\n\nCloses #{issue}")
}

/// The server command: install, then build and run the app in development mode for `issue` from the clone `clone`.
pub(super) fn dev_command(issue: u64, clone: &Path) -> String {
    let repo = clone.to_string_lossy().replace('\'', r"'\''");
    format!(
        "npm ci && {}={issue} {}='{repo}' cargo tauri dev",
        crate::dev_mode::ISSUE_VAR,
        crate::dev_mode::REPO_VAR
    )
}

#[cfg(test)]
mod tests;
