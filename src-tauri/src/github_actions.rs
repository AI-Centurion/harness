//! GitHub Actions, where a task's Claude can run instead of this Mac: the workflow that runs it (workflow.rs), the
//! GitHub App each run's access comes from (app.rs) and creating that App from a manifest (manifest.rs).

mod app;
mod manifest;
mod workflow;
pub(crate) use app::*;
pub(crate) use manifest::*;
pub(crate) use workflow::*;

#[cfg(test)]
mod tests;
