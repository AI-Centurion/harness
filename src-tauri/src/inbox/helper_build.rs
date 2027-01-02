//! Builds a service's helper program from this checkout, which takes a moment when nothing changed.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Where a helper's source is, and so how it is built.
pub enum HelperSource {
    /// A Go module, in this folder of the repository.
    GoModule(&'static str),
    /// A binary package of this repository's Cargo workspace.
    CargoPackage(&'static str),
}

/// The helper of the service called `name`, built into `folder` or Cargo's target folder.
// proof of concept: bundle the built helpers with the app, as harness-command is, before a release carries this.
pub fn build_helper(name: &str, source: &HelperSource, folder: &Path) -> Result<PathBuf, String> {
    if !cfg!(debug_assertions) {
        return Err(format!("{name} works only in a development build so far."));
    }
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let built = match source {
        HelperSource::GoModule(module) => {
            let program = folder.join("helper");
            // mautrix needs Go's second JSON library, which Go 1.26 still counts as an experiment.
            let mut go = Command::new("go");
            go.current_dir(repository.join(module)).env("GOEXPERIMENT", "jsonv2").args(["build", "-o"]).arg(&program).arg(".");
            run(name, "Go", go)?;
            program
        }
        HelperSource::CargoPackage(package) => {
            // What a Go helper built there before.
            let _ = std::fs::remove_file(folder.join("helper"));
            let mut cargo = Command::new("cargo");
            cargo.current_dir(repository).args(["build", "--message-format=json-render-diagnostics", "-p", package]);
            let messages = run(name, "Cargo", cargo)?;
            program_in_cargo_messages(&messages, package).ok_or_else(|| format!("Cargo built no {name} helper."))?
        }
    };
    Ok(built)
}

/// Runs `tool`'s `command`, giving its output.
fn run(name: &str, tool: &str, mut command: Command) -> Result<String, String> {
    let done = command.output().map_err(|e| format!("Could not run {tool} to build the {name} helper: {e}"))?;
    if !done.status.success() {
        return Err(format!("The {name} helper did not build: {}", String::from_utf8_lossy(&done.stderr)));
    }
    Ok(String::from_utf8_lossy(&done.stdout).into_owned())
}

/// The program Cargo says it built for `package`, among the JSON lines of `cargo build --message-format=json`.
fn program_in_cargo_messages(messages: &str, package: &str) -> Option<PathBuf> {
    messages
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|m| m["reason"] == "compiler-artifact" && m["target"]["name"] == package)
        .find_map(|m| m["executable"].as_str().map(PathBuf::from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_program_cargo_built_for_the_package() {
        let messages = [
            r#"{"reason":"compiler-artifact","target":{"name":"serde"},"executable":null}"#,
            "not JSON",
            r#"{"reason":"compiler-artifact","target":{"name":"harness-whatsapp"},"executable":"/t/debug/harness-whatsapp"}"#,
            r#"{"reason":"build-finished","success":true}"#,
        ]
        .join("\n");
        assert_eq!(program_in_cargo_messages(&messages, "harness-whatsapp"), Some(PathBuf::from("/t/debug/harness-whatsapp")));
        assert_eq!(program_in_cargo_messages(&messages, "other"), None);
    }
}
