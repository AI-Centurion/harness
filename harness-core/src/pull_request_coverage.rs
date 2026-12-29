//! `harness-command coverage`: measures the coverage of the files the branch's pull request changed, before and after,
//! and writes it into the pull request's description. The script that finds the commands, measures here and writes the
//! section is shared with the GitHub runners (github-runner/coverage.js); this adds the runs on GitHub (on_github.rs) of
//! the commands a workflow accepts.

mod on_github;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

use crate::git;

/// The script and the modules it imports, by file name.
const SCRIPTS: [(&str, &str); 4] = [
    ("coverage.js", include_str!("../../github-runner/coverage.js")),
    ("coverage-commands.js", include_str!("../../github-runner/coverage-commands.js")),
    ("coverage-section.js", include_str!("../../github-runner/coverage-section.js")),
    ("coverage-table.js", include_str!("../../github-runner/coverage-table.js")),
];

pub fn coverage_cli(args: &[String]) -> Result<String, String> {
    if !args.is_empty() {
        return Err(crate::usage("coverage"));
    }
    coverage_from(&std::env::current_dir().map_err(|e| e.to_string())?, &[])
}

/// `harness-command coverage` from folder `cwd`, `env` added to the script's variables.
fn coverage_from(cwd: &Path, env: &[(&str, &str)]) -> Result<String, String> {
    let root = PathBuf::from(git::run("git", cwd, &["rev-parse", "--show-toplevel"])?.trim());
    let script = ScriptFolder::write()?;
    let plan: Value = serde_json::from_str(&script.run(&root, &["commands".to_string()], env)?).map_err(|e| format!("The coverage script's plan is no JSON: {e}"))?;
    let commands: Vec<&str> = plan["commands"].as_array().into_iter().flatten().filter_map(|c| c["command"].as_str()).collect();
    let results = on_github::measure(&root, &commands, plan["pullRequest"].as_i64(), script.path())?;
    script.run(&root, &results, env)
}

/// A temporary folder holding the script, removed when dropped.
struct ScriptFolder(PathBuf);

impl ScriptFolder {
    fn write() -> Result<ScriptFolder, String> {
        // Numbered, as tests write several at once in one process.
        static WRITTEN: AtomicUsize = AtomicUsize::new(0);
        let number = WRITTEN.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("harness-coverage-script-{}-{number}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let script = ScriptFolder(folder);
        for (name, text) in SCRIPTS {
            std::fs::write(script.0.join(name), text).map_err(|e| e.to_string())?;
        }
        Ok(script)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    /// Runs the script with `args` from `root`, `env` added to its variables, and gives what it printed, or its errors.
    fn run(&self, root: &Path, args: &[String], env: &[(&str, &str)]) -> Result<String, String> {
        let mut node = Command::new("node");
        node.arg(self.0.join("coverage.js")).args(args).envs(env.iter().copied()).current_dir(root).stdin(Stdio::null()).stderr(Stdio::piped());
        let out = node.output().map_err(|e| format!("Could not run node, which harness-command coverage needs: {e}"))?;
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
        if out.status.success() { Ok(text(&out.stdout)) } else { Err(text(&out.stderr)) }
    }
}

impl Drop for ScriptFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests;
