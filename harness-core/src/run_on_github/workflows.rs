//! Which GitHub workflow accepts a command: one in the repository's `.github/workflows` that is started by hand
//! (`workflow_dispatch`) and whose `command` input lists it among its `options`. GitHub refuses any other value, so a
//! workflow runs nothing but its own options. Read with plain line parsing.

use std::path::Path;

/// A command as the workflow writes it, and the file name of the workflow that accepts it.
#[derive(Debug, PartialEq)]
pub struct AcceptedCommand {
    pub command: String,
    pub workflow: String,
}

/// The workflow in `folder`, a repository's root, that accepts `command`; the first by name when several do. None in
/// any other folder: workflows run their commands from the root.
pub fn accepting_workflow(folder: &Path, command: &str) -> Option<AcceptedCommand> {
    let command = without_redirect(command);
    let mut files: Vec<_> = std::fs::read_dir(folder.join(".github/workflows")).ok()?.flatten().map(|f| f.path()).collect();
    files.sort();
    let file = files.iter().find(|f| std::fs::read_to_string(f).is_ok_and(|text| accepted_commands(&text).contains(&command.as_str())))?;
    Some(AcceptedCommand { command, workflow: file.file_name()?.to_str()?.to_string() })
}

/// `command` with single spaces between its words and without a `2>&1` at its end, which changes nothing on GitHub.
fn without_redirect(command: &str) -> String {
    let words: Vec<&str> = command.split_whitespace().collect();
    words.strip_suffix(&["2>&1"]).unwrap_or(&words).join(" ")
}

/// The `options` of the `command` input in workflow `text`; none when it has no such input or is not started by hand.
fn accepted_commands(text: &str) -> Vec<&str> {
    let lines = || text.lines().map(|l| (l.len() - l.trim_start().len(), l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#'));
    let mut rest = lines().skip_while(|(_, l)| *l != "workflow_dispatch:").skip_while(|(_, l)| *l != "command:");
    let Some((command_indent, _)) = rest.next() else { return vec![] };
    rest.take_while(|(indent, _)| *indent > command_indent)
        .skip_while(|(_, l)| *l != "options:")
        .skip(1)
        .map_while(|(_, l)| l.strip_prefix("- "))
        .map(|option| option.trim().trim_matches(['"', '\'']))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARGO_TEST_YML: &str = include_str!("../../../.github/workflows/cargo-test.yml");

    #[test]
    fn the_repositorys_workflow_accepts_full_cargo_test_and_check_runs() {
        let accepted = [
            "cargo test --workspace",
            "cargo test",
            "cargo test -p harness-core",
            "cargo test -p harness",
            "cargo check",
            "cargo check --tests --manifest-path src-tauri/Cargo.toml",
            "cargo check --workspace",
            "cargo check --workspace --tests",
        ];
        assert_eq!(accepted_commands(CARGO_TEST_YML), accepted);
    }

    #[test]
    fn a_workflow_accepts_only_the_options_of_its_command_input() {
        let input = |name: &str| format!("on:\n  workflow_dispatch:\n    inputs:\n      {name}:\n        options:\n          # full runs\n          - \"npm test\"\n          - go test ./...\n      other:\n        options:\n          - no\n");
        assert_eq!(accepted_commands(&input("command")), ["npm test", "go test ./..."]);
        assert!(accepted_commands(&input("version")).is_empty());
        assert!(accepted_commands(&input("command").replace("workflow_dispatch", "workflow_call")).is_empty());
        let without_options = "on:\n  workflow_dispatch:\n    inputs:\n      command:\n        type: string\n      other:\n        options:\n          - no\n";
        assert!(accepted_commands(without_options).is_empty());
    }

    #[test]
    fn a_command_is_matched_whole_from_the_repositorys_root() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let accepted = |command: &str| accepting_workflow(root, command).map(|a| (a.command, a.workflow));
        let full_run = Some(("cargo test --workspace".to_string(), "cargo-test.yml".to_string()));
        assert_eq!(accepted("cargo test --workspace"), full_run);
        assert_eq!(accepted("  cargo  test --workspace 2>&1"), full_run);
        assert_eq!(accepted("npm test"), Some(("npm test".to_string(), "npm-test.yml".to_string())));
        assert_eq!(accepted("cargo llvm-cov --workspace"), Some(("cargo llvm-cov --workspace".to_string(), "cargo-coverage.yml".to_string())));
        assert_eq!(accepted("npm run coverage"), Some(("npm run coverage".to_string(), "npm-coverage.yml".to_string())));
        for command in ["/harness:deklonk changed functions", "/harness:deklonk worst function"] {
            assert_eq!(accepted(command), Some((command.to_string(), "deklonk.yml".to_string())));
        }
        for command in ["npm run e2e", "npm run e2e:update"] {
            assert_eq!(accepted(command), Some((command.to_string(), "e2e.yml".to_string())));
        }
        assert_eq!(accepted("npm run e2e -- --update-snapshots"), None);
        assert_eq!(accepted("cargo test one_test"), None);
        assert_eq!(accepting_workflow(&root.join("harness-core"), "cargo test"), None);
    }
}
