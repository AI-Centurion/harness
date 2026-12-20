//! Where a filed issue is built: a cloud environment on the user's fork, never this Mac. Each backend starts the
//! environment running scripts/cloud-build.sh (`setup_command`), which keeps the headless development copy up until
//! the environment is stopped, and stops it when the issue's pull request closes (builds.rs).

use super::*;

mod codespaces;
mod claude_cloud;
use claude_cloud::ClaudeCloud;
use codespaces::Codespaces;

/// The `environment` argument's values, as the issue reporter offers them.
pub(crate) const ENVIRONMENTS: [&str; 2] = ["codespaces", "claude"];

/// What a backend needs to start one build.
pub(super) struct Build<'a> {
    pub issue: u64,
    /// `owner/name` of the user's fork.
    pub fork: &'a str,
    pub branch: &'a str,
    /// The build link's secret (remote/build_link.rs).
    pub secret: &'a str,
    /// The file with another GitHub account's token, when the build runs as that account.
    pub token: Option<&'a Path>,
}

pub(super) trait CloudEnv {
    /// How the user knows it, in what `build_issue` answers.
    fn label(&self) -> &'static str;
    /// Makes the environment and starts the setup script there; gives back what names it, for `push` and `stop`.
    fn start(&self, app: &AppHandle, build: &Build) -> Result<String, String>;
    /// Pushes the issue's branch from the environment to the fork.
    fn push(&self, record: &Record) -> Result<(), String>;
    /// Ends the environment, and with it the development copy and its build link.
    fn stop(&self, record: &Record) -> Result<(), String>;
}

/// The backend the `environment` argument names.
pub(super) fn backend(name: &str) -> Result<Box<dyn CloudEnv>, String> {
    match name {
        "codespaces" => Ok(Box::new(Codespaces)),
        "claude" => Ok(Box::new(ClaudeCloud)),
        _ => Err(format!("environment must be one of {}.", ENVIRONMENTS.join(", "))),
    }
}

/// A folder of this build's own under the app's data folder, which a backend may start its work in.
fn build_folder(app: &AppHandle, issue: u64) -> Result<PathBuf, String> {
    let dir = crate::commands::settings::data_dir(app)?.join("cloud-builds").join(issue.to_string());
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not make {}: {e}", dir.display()))?;
    Ok(dir)
}

#[cfg(test)]
mod tests;
