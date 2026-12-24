//! The steps `harness-command check` runs, read from a GitHub Actions workflow with plain line parsing: the
//! single-line `- run: <cmd>` entries of each job under `jobs:`.

/// The side of the repository a step checks: `cargo` commands check the Rust code, anything else the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Rust,
    Ui,
}

/// One command of the workflow, with the job it is in and the side it checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub job: String,
    pub command: String,
    pub side: Side,
}

impl Step {
    pub fn new(job: &str, command: &str) -> Step {
        let side = if command.starts_with("cargo") { Side::Rust } else { Side::Ui };
        Step { job: job.to_string(), command: command.to_string(), side }
    }
}

/// Installs the UI's dependencies; `check` runs it only when they are out of date (check.rs `needs_npm_ci`).
pub const NPM_CI: &str = "npm ci";

/// The single-line `- run:` commands under `jobs:` in workflow `text`, each with its job, in file order, without
/// `npm ci` and without arguments taken from the environment after ` -- `. Multi-line runs (`run: |`) are left out: they set up CI's machine, not check the code.
pub fn steps_from_workflow(text: &str) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut in_jobs = false;
    let mut job = String::new();
    for line in text.lines() {
        let indent = line.len() - line.trim_start().len();
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if indent == 0 {
            in_jobs = trimmed == "jobs:";
            continue;
        }
        if !in_jobs {
            continue;
        }
        if indent == 2 {
            job = trimmed.trim_end_matches(':').to_string();
        } else if let Some(command) = trimmed.strip_prefix("- run:").map(str::trim) {
            // What follows ` -- $` picks one machine's share of the tests (check.yml); a check runs them all.
            let command = command.split(" -- $").next().unwrap_or(command);
            if !command.is_empty() && !command.starts_with(['|', '>']) && command != NPM_CI {
                steps.push(Step::new(&job, command));
            }
        }
    }
    steps
}
