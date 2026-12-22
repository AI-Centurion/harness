//! Narrows `npm test` to the tests a branch's changes reach. CI still runs every test.

use std::path::Path;

use super::Step;

/// Makes the `npm test` step run only the test files that import, directly or not, a file changed since the default
/// branch, committed or not. Only where `npm test` is exactly `vitest run`, whose `--changed` finds them, and
/// `origin/HEAD` says which branch is the default; elsewhere the step stays as it is.
pub fn narrow(steps: &mut [Step], dir: &Path) {
    let Some(step) = steps.iter_mut().find(|s| s.command == "npm test") else {
        return;
    };
    if !runs_vitest(dir) {
        return;
    }
    if let Some(branch) = crate::git::default_branch(dir) {
        step.command = format!(
            "npm test -- --changed {}",
            crate::tmux::shell_quote(&format!("origin/{branch}"))
        );
    }
}

/// Whether `dir`'s package.json has `vitest run` as its test script.
fn runs_vitest(dir: &Path) -> bool {
    let package = std::fs::read_to_string(dir.join("package.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    package.is_some_and(|p| p["scripts"]["test"] == "vitest run")
}
