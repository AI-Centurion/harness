//! The settings keys that hold a project's own settings.

/// The settings key of a project's instructions.
pub fn instructions_key(id: &str) -> String {
    format!("project_instructions:{id}")
}

/// The settings key of a project's last view and unsent text, one JSON object (see save_project_state).
pub fn state_key(id: &str) -> String {
    format!("project_state:{id}")
}

/// The settings key of a project's Claude account; absent or empty for the main login.
pub fn account_key(id: &str) -> String {
    format!("project_account:{id}")
}

/// The settings key of a project's own choice of the Claude account whose token its runs on GitHub use; absent or empty
/// to follow the app's.
pub fn github_runner_account_key(id: &str) -> String {
    format!("project_github_runner_account:{id}")
}

/// The app-wide Automatic switch: "false" when off, on when never saved.
pub const AUTOMATIC: &str = "automatic";

/// The settings key of a project's own Automatic switch: "1" on, "0" off, absent to follow `AUTOMATIC`.
pub fn automatic_key(id: &str) -> String {
    format!("project_automatic:{id}")
}

/// The settings key of a project's production quality switch: "1" when on.
pub fn production_key(id: &str) -> String {
    format!("project_production:{id}")
}

/// The settings key of a project's Work in Progress Limit: how many of its queue items are worked on at a time.
pub fn working_limit_key(id: &str) -> String {
    format!("project_working_limit:{id}")
}

/// The settings key of a project's Dependabot pull requests switch: "0" when off, on when never saved.
pub fn dependabot_prs_key(id: &str) -> String {
    format!("project_dependabot_prs:{id}")
}

/// The settings key of a project's per-folder Dependabot choices: a JSON map from folder path to bool.
pub fn dependabot_overrides_key(id: &str) -> String {
    format!("project_dependabot_overrides:{id}")
}

/// The settings key of a project's per-folder choice of which pull requests to show: a JSON map from folder path to `PrVisibility`.
pub fn pr_visibility_key(id: &str) -> String {
    format!("project_pr_visibility:{id}")
}
