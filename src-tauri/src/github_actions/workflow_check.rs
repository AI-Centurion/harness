//! Whether a repository's `claude-worker.yml` accepts what Harness sends, asked before a run is started: GitHub refuses
//! a run whose inputs differ from the file's.

use std::path::Path;

use harness_core::git::run;

use super::workflow::{repository, OPTIONS, WORKFLOW};

/// Refuses the repository in `folder` when its workflow is out of date or cannot be read. Reads the copy on the default
/// branch on GitHub, the one GitHub runs.
pub(crate) fn check_workflow_inputs(folder: &Path) -> Result<(), String> {
    let unread = |repository: &str, e: String| format!("Harness could not read .github/workflows/{WORKFLOW} of {repository} from GitHub, so it did not start the task there: {e}");
    let name = repository(folder).map_err(|e| unread(&folder.to_string_lossy(), e))?;
    let path = format!("repos/{name}/contents/.github/workflows/{WORKFLOW}");
    let text = run("gh", folder, &["api", &path, "-H", "Accept: application/vnd.github.raw"]).map_err(|e| unread(&name, e))?;
    match input_mismatch(&text) {
        Some(why) => Err(format!(
            "{name} cannot run tasks on GitHub: .github/workflows/{WORKFLOW} on its default branch is out of date. {why} \
             To fix it, replace that file with the short one in docs/tasks-on-github.md of AI-Centurion/harness, then try again."
        )),
        None => Ok(()),
    }
}

/// How the inputs of workflow `text` differ from the one input Harness sends; None when they fit.
fn input_mismatch(text: &str) -> Option<String> {
    let inputs = dispatch_inputs(text);
    if !inputs.iter().any(|(name, _)| *name == OPTIONS) {
        return Some(format!("It does not accept the input \"{OPTIONS}\", which Harness sends."));
    }
    let others: Vec<&str> = inputs.iter().filter(|(name, required)| *required && *name != OPTIONS).map(|(name, _)| *name).collect();
    (!others.is_empty()).then(|| format!("It requires inputs Harness does not send: {}.", others.join(", ")))
}

/// The inputs of workflow `text` when it is started by hand (`workflow_dispatch`), each with whether it is required.
/// Read with plain line parsing.
fn dispatch_inputs(text: &str) -> Vec<(&str, bool)> {
    let lines: Vec<(usize, &str)> = text
        .lines()
        .map(|l| (l.len() - l.trim_start().len(), l.split(" #").next().unwrap_or(l).trim()))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .collect();
    let inputs = nested_lines(nested_lines(&lines, "workflow_dispatch:"), "inputs:");
    let Some(&(name_indent, _)) = inputs.first() else { return vec![] };
    let names = inputs.iter().filter(|(indent, _)| *indent == name_indent);
    names.map(|(_, key)| (key.trim_end_matches(':'), nested_lines(inputs, key).iter().any(|(_, l)| *l == "required: true"))).collect()
}

/// The lines, each with its indent, nested under the first line `key` of `lines`.
fn nested_lines<'a, 'b>(lines: &'b [(usize, &'a str)], key: &str) -> &'b [(usize, &'a str)] {
    let Some(at) = lines.iter().position(|(_, l)| *l == key) else { return &[] };
    let nested = &lines[at + 1..];
    let end = nested.iter().position(|(indent, _)| *indent <= lines[at].0).unwrap_or(nested.len());
    &nested[..end]
}
