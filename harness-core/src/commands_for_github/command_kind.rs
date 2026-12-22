//! Which kind of work a command does, of those a GitHub Linux runner can do.

use crate::shell_text::{chained_commands, without_here_documents};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CommandKind {
    pub name: &'static str,
    /// The first words of a command of this kind.
    starts: &'static [&'static str],
    /// Whether several runners can each do a share. A cargo command cannot: most of it is compiling, which every
    /// runner would repeat.
    pub can_split: bool,
    /// The folder it leaves in a working tree.
    pub kept_folder: Option<&'static str>,
}

const CARGO_FOLDER: Option<&str> = Some("cargo-target");

const KINDS: &[CommandKind] = &[
    CommandKind {
        name: "cargo test",
        starts: &["cargo test", "cargo nextest"],
        can_split: false,
        kept_folder: CARGO_FOLDER,
    },
    CommandKind {
        name: "cargo clippy",
        starts: &["cargo clippy"],
        can_split: false,
        kept_folder: CARGO_FOLDER,
    },
    CommandKind {
        name: "cargo build",
        starts: &["cargo build", "cargo check"],
        can_split: false,
        kept_folder: CARGO_FOLDER,
    },
    CommandKind {
        name: "cargo llvm-cov",
        starts: &["cargo llvm-cov"],
        can_split: false,
        kept_folder: CARGO_FOLDER,
    },
    CommandKind {
        name: "cargo mutants",
        starts: &["cargo mutants"],
        can_split: true,
        kept_folder: None,
    },
    CommandKind {
        name: "npm test",
        starts: &["npm test", "npm run test", "vitest", "jest"],
        can_split: true,
        kept_folder: None,
    },
    CommandKind {
        name: "screenshot tests",
        starts: &["npm run e2e", "playwright test"],
        can_split: true,
        kept_folder: None,
    },
    CommandKind {
        name: "npm run build",
        starts: &["npm run build", "vite build", "next build"],
        can_split: false,
        kept_folder: None,
    },
    CommandKind {
        name: "go test",
        starts: &["go test"],
        can_split: true,
        kept_folder: None,
    },
    CommandKind {
        name: "go build",
        starts: &["go build", "go vet"],
        can_split: false,
        kept_folder: None,
    },
    CommandKind {
        name: "make test",
        starts: &["make test"],
        can_split: false,
        kept_folder: None,
    },
    CommandKind {
        name: "make lint",
        starts: &["make lint", "golangci-lint"],
        can_split: false,
        kept_folder: None,
    },
];

/// Words before a command that do not change what it runs.
const WRAPPERS: &[&str] = &["time", "npx", "nice", "env", "exec", "nohup"];
/// Commands that take time of their own beside the heavy one: they wait for something, or are `harness-command check`,
/// whose steps are recorded one by one.
const OTHER_SLOW_COMMANDS: &[&str] = &[
    "sleep",
    "gh",
    "until",
    "while",
    "harness-command check",
    "harness-command worktree",
];

/// The kind of the one heavy command in shell text `text`; None when there is none, when there are several kinds, as
/// the cost could be any one's, or when one of `OTHER_SLOW_COMMANDS` is with it.
pub fn command_kind(text: &str) -> Option<&'static CommandKind> {
    let text = without_here_documents(text);
    let mut found = None;
    for command in chained_commands(&text) {
        let command = without_wrappers(command);
        if OTHER_SLOW_COMMANDS
            .iter()
            .any(|slow| starts_with_words(&command, slow))
        {
            return None;
        }
        let Some(kind) = KINDS
            .iter()
            .find(|k| k.starts.iter().any(|s| starts_with_words(&command, s)))
        else {
            continue;
        };
        if found.is_some_and(|f| f != kind) {
            return None;
        }
        found = Some(kind);
    }
    found
}

/// `command` with single spaces, without an opening bracket, settings (`A=b`), `timeout <n>` and `WRAPPERS` before it.
fn without_wrappers(command: &str) -> String {
    let mut words = command
        .trim_start_matches(['(', '{'])
        .split_whitespace()
        .peekable();
    while let Some(word) = words.peek() {
        let is_setting = word
            .split_once('=')
            .is_some_and(|(name, _)| name.chars().all(|c| c.is_alphanumeric() || c == '_'));
        if *word == "timeout" {
            words.next();
        } else if !is_setting && !WRAPPERS.contains(word) {
            break;
        }
        words.next();
    }
    words.collect::<Vec<_>>().join(" ")
}

fn starts_with_words(command: &str, words: &str) -> bool {
    command
        .strip_prefix(words)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', ')', ':']))
}
