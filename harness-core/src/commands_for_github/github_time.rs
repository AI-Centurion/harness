//! How long a command would take on GitHub: from the time its repository's workflows take for that kind of command
//! where they run it, else from the processor time it used here.

use super::{CommandKind, RepositoryOnGithub};
use crate::db::RecordedRun;

/// The numbers of runners considered.
const RUNNERS: &[u32] = &[1, 2, 4, 8];
/// More runners are taken while doubling them saves at least this.
const LEAST_SAVED_BY_DOUBLING: f64 = 10.0;
/// The wait for a runner plus its setup, for a kind of command no workflow runs yet. A guess.
const UNMEASURED_WAIT_AND_SETUP: f64 = 75.0;
/// How many seconds a runner's core needs for a second of this Mac's. A guess.
const RUNNER_CORE_SLOWNESS: f64 = 2.0;

/// The time until the result is there, wait and setup included, on `runners` runners.
#[derive(Debug, Clone, PartialEq)]
pub struct GithubTime {
    pub seconds: f64,
    pub runners: u32,
    /// Whether one runner's time was measured in the repository's workflows, not estimated.
    pub measured: bool,
}

/// The time run `run` of kind `kind` would take on GitHub; None when no workflow runs the kind and the run's
/// processor time is unknown.
pub fn github_time(
    kind: &CommandKind,
    run: &RecordedRun,
    on_github: &RepositoryOnGithub,
) -> Option<GithubTime> {
    let measured = on_github.step_times.get(kind.name);
    let (wait_and_setup, work) = match measured {
        Some(step) => (step.wait_and_setup, step.seconds),
        None => (
            UNMEASURED_WAIT_AND_SETUP,
            work_on_one_runner(run, on_github.runner_cores)?,
        ),
    };
    let on = |runners: u32| wait_and_setup + work / f64::from(runners);
    let mut runners = 1;
    if kind.can_split {
        for &more in &RUNNERS[1..] {
            if on(runners) - on(more) < LEAST_SAVED_BY_DOUBLING {
                break;
            }
            runners = more;
        }
    }
    Some(GithubTime {
        seconds: on(runners),
        runners,
        measured: measured.is_some(),
    })
}

/// The run's processor time spread over as many of a runner's `cores` as it kept busy here.
fn work_on_one_runner(run: &RecordedRun, cores: u32) -> Option<f64> {
    let processor_seconds = run.processor_seconds?;
    let cores_used = (processor_seconds / run.seconds).clamp(1.0, f64::from(cores));
    Some(processor_seconds * RUNNER_CORE_SLOWNESS / cores_used)
}
