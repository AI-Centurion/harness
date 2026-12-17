//! `harness-command check`: runs a working tree's checks the way CI does, all at once, and prints one line per step
//! with only the error lines of the steps that failed. The steps come from `.github/workflows/check.yml`
//! (workflow.rs), plus cargo clippy where there is a `Cargo.toml`.

mod errors;
mod workflow;

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Instant;

pub use errors::error_lines;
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
/// none. Exit code 1 when a step failed or there is no workflow.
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
    let path = child_path();
    let workflow = steps_from_workflow(&text);
    let builds = workflow.iter().any(|s| s.command == BUILD);
    let mut steps: Vec<Step> = workflow.into_iter().filter(|s| s.command != BUILD && sides.contains(&s.side)).collect();
    if sides.contains(&Side::Rust) && dir.join("Cargo.toml").is_file() {
        steps.push(Step::new("clippy", CLIPPY));
    }
    let mut setup_commands = Vec::new();
    if needs_npm_ci(dir) {
        setup_commands.push(NPM_CI);
    }
    if sides.contains(&Side::Rust) && builds && !dir.join("dist").is_dir() {
        setup_commands.push(BUILD);
    }
    for command in setup_commands {
        if !report(&run_step(command, &path)) {
            return 1;
        }
    }
    let results = run_parallel(&steps, &path);
    let failed = results.iter().filter(|r| !report(r)).count();
    i32::from(failed > 0)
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

/// How a step went: its command, whether it passed, how long it took and what it printed.
pub struct Outcome {
    pub command: String,
    pub passed: bool,
    pub seconds: f64,
    pub output: String,
}

/// Runs every step at once, one thread each, and gives their outcomes in the order they finished.
pub fn run_parallel(steps: &[Step], path: &str) -> Vec<Outcome> {
    let (sender, receiver) = mpsc::channel();
    std::thread::scope(|scope| {
        for step in steps {
            let sender = sender.clone();
            scope.spawn(move || sender.send(run_step(&step.command, path)));
        }
        drop(sender);
        receiver.iter().collect()
    })
}

/// Runs `command` with `sh -c` in the current folder with `path` as its PATH, its stdout and stderr together.
fn run_step(command: &str, path: &str) -> Outcome {
    let start = Instant::now();
    let result = Command::new("sh")
        .arg("-c")
        .arg(format!("exec 2>&1\n{command}"))
        .env("PATH", path)
        .stdin(Stdio::null())
        .output();
    let (passed, output) = match result {
        Ok(out) => (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned()),
        Err(e) => (false, format!("Could not start sh: {e}")),
    };
    Outcome { command: command.to_string(), passed, seconds: start.elapsed().as_secs_f64(), output }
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
