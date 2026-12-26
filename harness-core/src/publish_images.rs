//! `harness-command publish-images <file>...`: puts pictures where a pull request's description can show them.

use std::path::Path;
use std::process::{Command, Stdio};

/// What does it, shared with the GitHub runners, which have no Harness.
const PUBLISH: &str = include_str!("publish_images/publish.sh");

pub fn publish_images_cli(args: &[String]) -> Result<String, String> {
    if args.is_empty() {
        return Err(crate::usage("publish-images"));
    }
    publish(Path::new("."), args, &[])
}

/// Publishes `files` from the repository at `cwd` and gives the Markdown that shows them; `env` is added to the script's
/// variables.
fn publish(cwd: &Path, files: &[String], env: &[(&str, &str)]) -> Result<String, String> {
    let mut script = Command::new("sh");
    script.args(["-c", PUBLISH, "publish-images"]).args(files).envs(env.iter().copied()).current_dir(cwd).stdin(Stdio::null());
    let out = script.output().map_err(|e| format!("Could not run sh: {e}"))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
    if out.status.success() { Ok(text(&out.stdout)) } else { Err(text(&out.stderr)) }
}

#[cfg(test)]
mod tests;
