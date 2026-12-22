//! `harness-command check`: runs a working tree's checks the way CI does, all at once, and prints one line per step
//! with only the error lines of the steps that failed. The steps come from `.github/workflows/check.yml`
//! (workflow.rs), plus cargo clippy where there is a `Cargo.toml`.

mod errors;
mod lock;
mod run;
mod workflow;

use std::path::Path;

pub use errors::error_lines;
pub use run::{run_parallel, run_step, Outcome};
pub use workflow::{steps_from_workflow, Side, Step, NPM_CI};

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

/// `harness-command check [--rust | --ui]`, run in a working tree: the steps of the sides the flags name, both with
/// none, once no other checks run on this Mac (lock.rs). Exit code 1 when a step failed or there is no workflow.
pub fn run_cli(args: &[String]) -> i32 {
    let Some(sides) = sides(args) else {
        eprintln!("{}", crate::usage("check"));
        return 1;
    };
    let dir = Path::new(".");
    let Ok(text) = std::fs::read_to_string(dir.join(WORKFLOW)) else {
        let here = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
        eprintln!("No {WORKFLOW} in {here}: check runs the steps of that file. Run the checks the brief or CLAUDE.md names.");
        return 1;
    };
    let _lock = wait_for_other_checks();
    let path = child_path();
    let plan = plan(&text, &sides, dir);
    for command in plan.setup {
        if !report(&run_step(command, &path)) {
            return 1;
        }
    }
    let results = run_parallel(&plan.steps, &path);
    let failed = results.iter().filter(|r| !report(r)).count();
    i32::from(failed > 0)
}

/// Holds the checks lock, saying so when it has to wait. None when the file cannot be locked: the checks then run anyway.
fn wait_for_other_checks() -> Option<std::fs::File> {
    let home = std::env::var("HOME").ok()?;
    let waiting = || eprintln!("Other checks are running on this Mac; these start when they finish.");
    lock::lock_checks(&lock::checks_lock_path(&home), waiting)
        .inspect_err(|e| eprintln!("Could not wait for other checks on this Mac, so these run now: {e}"))
        .ok()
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
    let mut steps: Vec<Step> = workflow.into_iter().filter(|s| s.command != BUILD && sides.contains(&s.side)).collect();
    if rust && dir.join("Cargo.toml").is_file() {
        steps.push(Step::new("clippy", CLIPPY));
    }
    Plan { setup, steps }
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
    Some(if sides.is_empty() { vec![Side::Rust, Side::Ui] } else { sides })
}

/// Whether `dir`'s UI dependencies need installing: it has a `package-lock.json`, and `node_modules` is missing or
/// older than it.
pub fn needs_npm_ci(dir: &Path) -> bool {
    let modified = |name: &str| std::fs::metadata(dir.join(name)).and_then(|m| m.modified()).ok();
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
    TOOL_DIRS.iter().filter(|d| Path::new(d).is_dir()).fold(search_path::for_agents(), |path, dir| search_path::with_dir(&path, dir))
}

#[cfg(test)]
mod tests;
