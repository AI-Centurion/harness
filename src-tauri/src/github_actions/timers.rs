//! A repository's timers on GitHub: the workflow that fires them (timers/workflow_file.rs), reading and changing it there
//! in a pull request (timers/repository.rs), and what its runs did (timers/results.rs). Pull requests are opened with
//! this Mac's own `gh` login, as Harness's App may not change workflow files.

#[cfg(test)]
mod gh_tests;
mod repository;
mod results;
mod workflow_file;
pub(crate) use repository::*;
pub(crate) use results::*;
pub(crate) use workflow_file::*;
