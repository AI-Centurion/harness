//! Refusing to turn on GitHub's auto-merge for a draft pull request: a draft merges only after someone marks it ready.

use super::*;

/// Why pull request `n` in `cwd` may not have its auto-merge turned on: it is a draft. `gh`'s error when it cannot say.
pub(super) fn refuse_draft(cwd: &Path, n: &str) -> Result<(), String> {
    let out = run("gh", cwd, &["pr", "view", n, "--json", "isDraft"])?;
    let pr: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    if pr["isDraft"] == true {
        return Err("The pull request is a draft. Mark it ready for review first.".into());
    }
    Ok(())
}
