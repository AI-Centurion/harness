//! GitHub Actions, where a task's Claude can run instead of this Mac: the workflow that runs it (workflow.rs), the
//! check that a repository's copy of it is up to date (workflow_check.rs), the GitHub App each run's access comes from
//! (app.rs), the Claude token it signs in with (claude_token.rs) and creating that App from a manifest (manifest.rs).

mod app;
mod claude_token;
mod manifest;
mod workflow;
mod workflow_check;
pub(crate) use app::*;
pub(crate) use claude_token::*;
pub(crate) use manifest::*;
pub(crate) use workflow::*;
pub(crate) use workflow_check::*;

#[cfg(test)]
mod tests;
