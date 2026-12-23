//! GitHub Actions, where a task's Claude can run instead of this Mac: the workflow that runs it (workflow.rs) and the
//! GitHub App each run's access comes from (app.rs).

mod app;
mod workflow;
pub(crate) use app::*;
pub(crate) use workflow::*;

#[cfg(test)]
mod tests;
