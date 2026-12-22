//! `harness-command check`: runs a working tree's checks the way CI does, all at once, and prints one line per step
//! with only the error lines of the steps that failed. The steps come from `.github/workflows/check.yml`
//! (workflow.rs), plus cargo clippy where there is a `Cargo.toml`. Checks in different working trees take turns
//! (turn.rs), and of Vitest's tests only those the branch's changes reach run (affected.rs). For an agent, the steps a
//! GitHub workflow accepts run there instead (run_on_github.rs).

mod affected;
mod errors;
mod run;
mod step_record;
mod turn;
mod workflow;

use std::path::{Path, PathBuf};
use std::time::Instant;

pub use errors::error_lines;
pub use run::{run_parallel, run_step, Outcome};
pub use step_record::StepRecords;
pub use workflow::{steps_from_workflow, Side, Step, NPM_CI};

use crate::run_on_github::{accepting_workflow, run_on_github};
use crate::search_path;

/// The workflow whose steps `check` runs, from the working tree's root.
pub const WORKFLOW: &str = ".github/workflows/check.yml";

/// Builds the UI into `dist/`, which Tauri reads while the Rust code compiles; run before the Rust steps when `dist/`
/// is missing, never as a check of its own.
const BUILD: &str = "npm run build";

/// Lints the Rust code, failing on clippy's errors only: the tree has warnings `-D warnings` would fail.
const CLIPPY: &str = "cargo clippy --workspace --all-targets";

/// Folders added to the steps' PATH when they exist, so `npm`, `npx` and `node` are found from a bare PATH.
const TOOL_DIRS: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin"];

/// `harness-command check [--rust | --ui] [--all]`, run in a working tree: the steps of the sides the flags name, both
/// with none; `--all` runs every test. Exit code 1 when a step failed, there is no workflow or its turn did not come.
pub fn run_cli(args: &[String]) -> i32 {
    let (all_flags, side_flags): (Vec<String>, Vec<String>) =
        args.iter().cloned().partition(|a| a == "--all");
    let Some(sides) = sides(&side_flags) else {
        eprintln!("{}", crate::usage("check"));
        return 1;
    };
    let dir = Path::new(".");
    let Ok(text) = std::fs::read_to_string(dir.join(WORKFLOW)) else {
        let here = std::env::current_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        eprintln!("No {WORKFLOW} in {here}: check runs the steps of that file. Run the checks the brief or CLAUDE.md names.");
        return 1;
    };
    let path = child_path();
    let mut plan = plan(&text, &sides, dir);
    // Only an agent is sent GitHub's results; anyone else's check runs every step here.
    let on_github = if crate::cli::calling_item().is_ok() {
        take_steps_for_github(&mut plan.steps, dir)
    } else {
        vec![]
    };
    if !on_github.is_empty() {
        println!(
            "{}\n",
            run_on_github(&on_github).unwrap_or_else(|not_started| not_started)
        );
    }
    // After GitHub's steps are taken out, as a narrowed command is none a workflow accepts.
    if all_flags.is_empty() {
        affected::narrow(&mut plan.steps, dir);
    }
    let asked = Instant::now();
    let Some(_turn) = take_turn() else {
        eprintln!("Nothing was checked: another check on this Mac is still running. Run this command again.");
        return 1;
    };
    let records = StepRecords {
        files: crate::command_runs::run_files_folder(&home()),
        waited: asked.elapsed(),
    };
    for command in plan.setup {
        if !report(&run_step(command, &path, &records)) {
            return 1;
        }
    }
    let mut failed = false;
    run_parallel(&plan.steps, &path, &records, |outcome| {
        failed |= !report(outcome)
    });
    i32::from(failed)
}

/// This check's turn among those on this Mac, None when it did not come in time. The lock is in the build caches'
/// folder, where sandboxed agents may write; Harness's own `npm run e2e` (package.json) holds the same file.
fn take_turn() -> Option<turn::Turn> {
    let caches = crate::git::caches_root(&home());
    let _ = std::fs::create_dir_all(&caches);
    turn::take(&caches.join(".check.lock"), turn::LONGEST_WAIT, &|line| {
        println!("{line}")
    })
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

/// What `check` runs: the setup commands one after another, then the steps at once.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    pub setup: Vec<&'static str>,
    pub steps: Vec<Step>,
}

/// The plan for workflow `text` in working tree `dir` on `sides`: `npm ci` when `needs_npm_ci`, the workflow's
/// `npm run build` when a Rust side runs and `dist/` is missing, the steps of `sides`, and clippy for a Rust side with
/// a `Cargo.toml`.
pub fn plan(text: &str, sides: &[Side], dir: &Path) -> Plan {
    let workflow = steps_from_workflow(text);
    let rust = sides.contains(&Side::Rust);
    let mut setup = Vec::new();
    if needs_npm_ci(dir) {
        setup.push(NPM_CI);
    }
    if rust && workflow.iter().any(|s| s.command == BUILD) && !dir.join("dist").is_dir() {
        setup.push(BUILD);
    }
    let mut steps: Vec<Step> = workflow
        .into_iter()
        .filter(|s| s.command != BUILD && sides.contains(&s.side))
        .collect();
    if rust && dir.join("Cargo.toml").is_file() {
        steps.push(Step::new("clippy", CLIPPY));
    }
    Plan { setup, steps }
}

/// Takes out of `steps` those a GitHub workflow in `dir` accepts (run_on_github.rs), and gives their commands.
fn take_steps_for_github(steps: &mut Vec<Step>, dir: &Path) -> Vec<String> {
    let (on_github, here): (Vec<Step>, Vec<Step>) = std::mem::take(steps)
        .into_iter()
        .partition(|s| accepting_workflow(dir, &s.command).is_some());
    *steps = here;
    on_github.into_iter().map(|s| s.command).collect()
}

/// The sides `args` name: `--rust`, `--ui`, or both when there is no flag. None for any other argument.
pub fn sides(args: &[String]) -> Option<Vec<Side>> {
    let mut sides = Vec::new();
    for arg in args {
        sides.push(match arg.as_str() {
            "--rust" => Side::Rust,
            "--ui" => Side::Ui,
            _ => return None,
        });
    }
    Some(if sides.is_empty() {
        vec![Side::Rust, Side::Ui]
    } else {
        sides
    })
}

/// Whether `dir`'s UI dependencies need installing: it has a `package-lock.json`, and `node_modules` is missing or
/// older than it.
pub fn needs_npm_ci(dir: &Path) -> bool {
    let modified = |name: &str| {
        std::fs::metadata(dir.join(name))
            .and_then(|m| m.modified())
            .ok()
    };
    match (modified("package-lock.json"), modified("node_modules")) {
        (None, _) => false,
        (Some(_), None) => true,
        (Some(lock), Some(modules)) => modules < lock,
    }
}

/// Prints `outcome`'s line, and its error lines when it failed; gives whether it passed.
fn report(outcome: &Outcome) -> bool {
    let mark = if outcome.passed { '✓' } else { '✗' };
    println!("{mark} {} ({:.0}s)", outcome.command, outcome.seconds);
    if !outcome.passed {
        println!("{}\n", error_lines(&outcome.output));
    }
    outcome.passed
}

/// The agents' PATH (search_path.rs `for_agents`, with ~/.cargo/bin) and the `TOOL_DIRS` that exist.
fn child_path() -> String {
    TOOL_DIRS
        .iter()
        .filter(|d| Path::new(d).is_dir())
        .fold(search_path::for_agents(), |path, dir| {
            search_path::with_dir(&path, dir)
        })
}

#[cfg(test)]
mod tests;
