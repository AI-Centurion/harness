//! The issue the contribute tools build, and what they write from it: its branch, the start comment, the pull
//! request's body, and the command and task that set up and run the development copy in a cloud environment.

use super::*;

/// The parts of a HARNESS_REPO issue the contribute tools read.
pub(super) struct Issue {
    pub title: String,
    pub bug: bool,
    /// The bodies of the comments, with their authors' logins.
    comments: Vec<(String, String)>,
}

impl Issue {
    pub fn read(home: &Path, issue: u64) -> Result<Issue, String> {
        let json = gh(home, &["issue", "view", &issue.to_string(), "--repo", HARNESS_REPO, "--json", "title,state,labels,comments"])?;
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

/// What runs in the fork's clone in a cloud environment: scripts/cloud-build.sh, which checks out and pushes
/// `branch`, builds, and keeps the headless development copy for `issue` running.
pub(super) fn setup_command(issue: u64, branch: &str) -> String {
    format!("bash scripts/cloud-build.sh {issue} {}", crate::tmux::shell_quote(branch))
}

/// What a Claude Code cloud session on the fork is started on: write the build link's secret where the setup script
/// reads it, then run that script and keep it running. The secret is in the session's task, as nothing else reaches it.
pub(super) fn cloud_task(issue: u64, branch: &str, secret: &str) -> String {
    let put = harness_core::codespace::put_file_command("link");
    format!(
        "Set up a development copy of Harness for issue #{issue} and keep it running. In the repository's folder, run \
         `printf %s '{secret}' | ({put})`, then run `{}` in the background with its output going to \
         ~/.harness-build/log, and keep this session open while it runs. It takes several minutes; when \
         ~/.harness-build/log ends with an error, say what it was. Never print the secret.",
        setup_command(issue, branch)
    )
}

#[cfg(test)]
mod tests;
