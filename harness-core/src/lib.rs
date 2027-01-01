//! What the `harness` commands an agent or Claude Code runs need, without the app's window: the database, git, tmux,
//! the agents' accounts and sessions, and the commands themselves (`HARNESS_COMMANDS`, `HOOK_COMMANDS`, `dispatch`).
//! Both the app (`harness`) and the small `harness-command` binary that Claude Code's status line and hooks run link
//! it; it links no Tauri, WebKit or AppKit, so a command starts in a few milliseconds.

#[cfg(windows)]
compile_error!("Harness does not support Windows.");

pub mod accounts;
pub mod agent;
pub mod check;
pub mod cli;
pub mod code;
pub mod command_runs;
pub mod curl;
pub mod commands_for_github;
pub mod db;
pub mod folder_sizes;
pub mod git;
pub mod global_metrics;
pub mod jira;
pub mod kache;
pub mod names;
mod poll_github;
pub mod pr;
pub mod prompts;
pub mod proxy;
pub mod pull_request_coverage;
pub mod queue;
pub mod run_on_github;
pub mod publish_images;
pub mod screenshot;
pub mod search_path;
pub mod secrets;
pub mod servers;
pub mod sessions;
pub mod shell_text;
pub mod temporary_folders;
pub mod timers;
pub mod tmux;
pub mod tool_caches;
pub mod usage;
pub mod workflow_run;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;

pub type Db = Mutex<Connection>;

pub fn with_db<T>(db: &Db, f: impl FnOnce(&Connection) -> Result<T, String>) -> Result<T, String> {
    f(&*db.lock().map_err(|e| e.to_string())?)
}

/// The app's identifier, naming its data folder; a debug build's differs, so `cargo tauri dev` never opens the
/// installed app's database and queue.
pub fn identifier() -> &'static str {
    if cfg!(debug_assertions) { "dev.harness.desktop.dev" } else { "dev.harness.desktop" }
}

/// The binary that runs the `harness` commands and hooks: `harness-command` next to the running binary `exe`, which
/// starts without loading the app's window libraries; `exe` itself when it is missing, as in a build without it.
pub fn command_binary(exe: PathBuf) -> PathBuf {
    let command = exe.with_file_name("harness-command");
    if command.is_file() { command } else { exe }
}

/// A `harness` command an agent runs: its words (`name`), its usage line, what it does, and what runs it, which prints
/// its output and returns the exit code. The CLI's dispatch, its usage text and usage errors (`usage`), and the message
/// that tells running agents about a command an update added (queue.rs `announce_commands`) all read from this table.
pub struct HarnessCommand {
    pub name: &'static str,
    pub usage: &'static str,
    pub about: &'static str,
    pub run: fn(&[String]) -> i32,
}

/// Every `harness` command an agent may run. Each name is unique, and no name is the start of another.
pub const HARNESS_COMMANDS: &[HarnessCommand] = &[
    HarnessCommand {
        name: "secret request",
        usage: "secret request <name> \"<why it is needed / where to get it from if known>\"",
        about: "Ask the user for a secret, never in the chat. Prints the path of a file that holds it: use that path inside commands, as in \"$(cat <path>)\", and never print the value. Give it a 10-minute Bash timeout.",
        run: secrets::request,
    },
    HarnessCommand { name: "secret done", usage: "secret done <path>", about: "Delete the secret's file once you are done with it.", run: secrets::done },
    HarnessCommand {
        name: "queue add",
        usage: "queue add <file>",
        about: "Queue the file's text in this project.",
        run: |a| print(cli::queue_add(a).map(|id| id.to_string())),
    },
    HarnessCommand {
        name: "queue cleanup",
        usage: "queue cleanup <file>",
        about: "Queue the file's text as a chore.",
        run: |a| print(cli::queue_cleanup(a).map(|id| id.to_string())),
    },
    HarnessCommand {
        name: "queue move",
        usage: "queue move <number> <project name or id>",
        about: "Move a queue item to another project.",
        run: |a| print(cli::queue_move(a)),
    },
    HarnessCommand {
        name: "conversation move",
        usage: "conversation move <project name or id>",
        about: "Move this conversation to another project: a new one there picks up from it, and this one ends.",
        run: |a| print(cli::conversation_move(a)),
    },
    HarnessCommand {
        name: "queue projects",
        usage: "queue projects",
        about: "List the projects: id, name and folders.",
        run: |a| print(cli::queue_projects(a)),
    },
    HarnessCommand {
        name: "timer add",
        usage: "timer add \"<cron>\" <prompt file> [--github <owner/name>] [--secret <NAME>]...",
        about: "Start a conversation with the file's text each time the 5-field cron string matches, in local time. With --github, GitHub Actions runs it in that repository instead, also while this Mac is off, and its findings are issues there; --secret names a secret of that repository it may read.",
        run: |a| print(cli::timer_add(a)),
    },
    HarnessCommand {
        name: "timer remove",
        usage: "timer remove <timer>",
        about: "Remove a timer and its findings.",
        run: |a| print(cli::timer_remove(a)),
    },
    HarnessCommand {
        name: "timer finding",
        usage: "timer finding <file>",
        about: "In a conversation a timer started: record the file's text as one finding. Run it once per issue.",
        run: |a| print(cli::timer_finding(a)),
    },
    HarnessCommand {
        name: "item tick",
        usage: "item tick <number> \"<box text>\"",
        about: "Tick the box with this text in a queue item's brief.",
        run: |a| print(cli::item_tick(a).map(|()| String::new())),
    },
    HarnessCommand {
        name: "item open-boxes",
        usage: "item open-boxes <number>",
        about: "Print the unticked boxes of a queue item's brief, as `item tick` takes them.",
        run: |a| print(cli::item_open_boxes(a)),
    },
    HarnessCommand {
        name: "item show",
        usage: "item show <number> [--history] [--transcript]",
        about: "Print a queue item or conversation of any project, finished and archived ones too. --history adds its notes and renames, --transcript what was said. Use it instead of sqlite3 or Claude's session files.",
        run: |a| print(cli::item_show(a)),
    },
    HarnessCommand {
        name: "message",
        usage: "message <number> \"<text>\"",
        about: "Post <text> into a conversation as if the user had typed it.",
        run: |a| print(cli::message_cli(a)),
    },
    HarnessCommand {
        name: "automerge stop",
        usage: "automerge stop \"<why>\"",
        about: "Turn off automerge for your item when you have a new question for the user.",
        run: |a| print(cli::automerge_stop(a)),
    },
    HarnessCommand {
        name: "comment reply",
        usage: "comment reply <reply id> \"<text>\" [--resolve]",
        about: "Reply to a comment on your pull request, by the reply id Harness gave with it. --resolve also resolves its thread: only for one you fixed.",
        run: |a| print(cli::comment_reply(a)),
    },
    HarnessCommand {
        name: "server",
        usage: "server [--user-facing] [--wait] [--database <name>] <name> <url> \"<command>\" | server stop <name>",
        about: "Start every server with this, not as a background task, on a port no other server uses. Copies this working tree and runs <command> on the copy as a server at <url>, and prints its process id. With --user-facing it is for the user to look at: listed on the project's row until the user deletes it, and opened in the user's browser on its first start, not on a restart. Without, it is yours for tests and builds: hidden, and stopped when you end. With --wait the command returns once <url> answers; if the server exits first, or does not answer within 90 seconds, it fails and prints the end of the server's log. With --database, Harness drops the database <name> of this Mac's Postgres when the server is stopped for good, and keeps it when the server is restarted: name a copy you made for this server, whose name starts with preview_. Run it again with the same <name> to restart the server: the old one stops and is deleted, and a fresh copy of this working tree runs the new command. Stop a server you no longer need, and say so: `server stop <name>` stops the project's server called <name>, with or without --user-facing, deletes its copy and takes it off the project's row, as Delete does; with no such server it lists the names there are.",
        run: |a| print(servers::server_cli(a)),
    },
    HarnessCommand {
        name: "check",
        usage: "check [--rust | --ui] [--all]",
        about: "Run this working tree's checks from .github/workflows/check.yml at once, plus cargo clippy when that file does not run it, after npm ci when node_modules is out of date. Prints one line per step and the error lines of each failed one; --rust or --ui runs one side only. Where `npm test` is `vitest run`, only the tests that import a file changed since the default branch run; --all runs every test. For an agent, a step that a GitHub workflow accepts runs there, not here, on the pushed commit, so commit and push first: the check starts it as run-on-github does, and says so when it could not. One working tree on this Mac runs its checks at a time: another waits up to 5 minutes for its turn, then stops without checking anything and says to run it again. Do not pipe it to tail, which hides its progress. Give it a 10-minute Bash timeout.",
        run: check::run_cli,
    },
    HarnessCommand {
        name: "run-on-github",
        usage: "run-on-github [--pull-request <number>] \"<command>\" [\"<command>\" ...]",
        about: "Run tests, a build, a docker build, coverage, screenshots or a /harness:deklonk command on GitHub instead of on this Mac; a quick run of the few tests you are working on needs none of this. Starts each <command> a GitHub workflow accepts, on the branch's pushed commit, so commit and push first. Returns at once and names the commands to run here. Harness sends you one message with the results when all it started have finished, so go on or end your turn. Give one command per argument, not a chain (`a && b`), from the folder it runs in. --pull-request is for a command about a pull request other than the branch's own.",
        run: |a| print(run_on_github::run_on_github(a)),
    },
    HarnessCommand {
        name: "commands-to-move-to-github",
        usage: "commands-to-move-to-github [<days>]",
        about: "Print which commands agents ran here in the last day, or <days>, would be better run on GitHub.",
        run: |a| print(commands_for_github::commands_to_move_cli(a)),
    },
    HarnessCommand {
        name: "worktree",
        usage: "worktree <branch>",
        about: "Take a working tree of this repository with <branch> checked out and print its path, trying every 10 seconds for 2 minutes while every tree is in use. A queue worker leaves out <branch> and gets its folder, branch and report file: run it before anything else, after being idle, and when the folder is gone; it restores your uncommitted files. If it gives up, run it again, which keeps your place in the line. If it says the disk is nearly full, tell the user. Give it a 10-minute Bash timeout.",
        run: |a| print(cli::worktree_cli(a)),
    },
    HarnessCommand {
        name: "pr",
        usage: "pr [--wait]",
        about: "Show this branch's pull request, each check's result and the failing log lines. Use it instead of gh pr checks, gh run or a sleep loop. --wait first waits until no check runs: use run_in_background and end your turn.",
        run: |a| print(pr::pr_cli(a)),
    },
    HarnessCommand {
        name: "workflow-run",
        usage: "workflow-run [<run id> | --branch <branch>] [--repository <owner/name>] [--wait]",
        about: "Show a GitHub Actions run that is not one of the pull request's checks, such as a release, with the failing log lines. Use it instead of gh run. With --branch, shows the newest run of each workflow on that branch; with neither, on this one. --wait first waits until they end: use run_in_background and end your turn.",
        run: |a| print(workflow_run::workflow_run_cli(a)),
    },
    HarnessCommand {
        name: "screenshot",
        usage: "screenshot <url> <file> [--phone] [--click \"<button text>\"]",
        about: "Save a picture of a web page (.png or .jpg) and print its console errors. --phone takes it at phone size; --click presses a button first. Write a browser script only for more steps than that.",
        run: |a| print(screenshot::screenshot_cli(a)),
    },
    HarnessCommand {
        name: "publish-images",
        usage: "publish-images <file>...",
        about: "Put pictures on the repository's pr-images branch and print the Markdown that shows them in a pull request. Everyone who can read the repository sees them: no secrets or private data.",
        run: |a| print(publish_images::publish_images_cli(a)),
    },
    HarnessCommand {
        name: "coverage",
        usage: "coverage",
        about: "Measure the coverage of the files your pull request changed and write the table into its description. Commit and push first. Run it with run_in_background and end your turn.",
        run: |a| print(pull_request_coverage::coverage_cli(a)),
    },
    HarnessCommand {
        name: "code def",
        usage: "code def <name>",
        about: "Print each definition of <name> (Foo::bar or Foo.bar for bar in Foo) with its path, line numbers and whole body. Use the code commands instead of grep and sed; they read Rust, TypeScript, TSX, JavaScript, Python, Go, Java, Kotlin, C, C++, C#, Ruby, PHP, Swift and shell.",
        run: code::def_cli,
    },
    HarnessCommand {
        name: "code refs",
        usage: "code refs <name>",
        about: "List each line that uses <name>, with the definition it is in.",
        run: code::refs_cli,
    },
    HarnessCommand {
        name: "code outline",
        usage: "code outline <file>",
        about: "List the definitions in <file> with their line ranges.",
        run: code::outline_cli,
    },
];

/// Prints what a command gave: its output on stdout (nothing when it is empty) for 0, or its error on stderr for 1.
fn print(result: Result<String, String>) -> i32 {
    match result {
        Ok(out) if out.is_empty() => 0,
        Ok(out) => {
            println!("{out}");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// The command in `HARNESS_COMMANDS` whose words start `args`, with the arguments after them.
fn find_command(args: &[String]) -> Option<(&'static HarnessCommand, &[String])> {
    HARNESS_COMMANDS.iter().find_map(|c| {
        let words: Vec<&str> = c.name.split(' ').collect();
        let matches = args.len() >= words.len() && args.iter().zip(&words).all(|(a, w)| a == w);
        matches.then(|| (c, &args[words.len()..]))
    })
}

/// The usage error of command `name`: `Usage: harness-command <its usage line>`.
pub fn usage(name: &str) -> String {
    let line = HARNESS_COMMANDS.iter().find(|c| c.name == name).map_or(name, |c| c.usage);
    format!("Usage: harness-command {line}")
}

/// What `--help` prints: every command in `HARNESS_COMMANDS` with what it does. `opens_app` says whether the binary
/// opens the Harness app when given no command, as the app does and `harness-command` does not. Agents get the help of
/// `harness-command` in their prompt (queue/command_help.rs), so it leaves out the hooks.
pub fn help(opens_app: bool) -> String {
    let line = |usage: &str, about: &str| format!("  {usage}\n      {about}\n");
    let commands: String = HARNESS_COMMANDS.iter().map(|c| line(c.usage, c.about)).collect();
    let commands = commands + &line("-h, --help", "Show this text.");
    if !opens_app {
        return format!("Usage: harness-command <command>\n\nCommands:\n{commands}");
    }
    let hooks: String = HOOK_COMMANDS.iter().map(|(name, about)| line(&format!("{name} <dir>"), about)).collect();
    format!(
        "Usage: harness [command]\n\nWith no command, opens the Harness app. Commands:\n{commands}\nRun by Claude Code as a session's status line and hooks, not by hand:\n{hooks}"
    )
}

/// The hook commands Claude Code runs with a session's folder (usage.rs `run`), each with what it does.
pub const HOOK_COMMANDS: &[(&str, &str)] = &[
    ("statusline", "The session's status line: records its usage and context window for <dir>."),
    ("limit-hit", "Hook for a refused request: marks the session's account as at its limit."),
    ("stop-failure", "Hook for a turn that ended in an error: records the failed turn."),
    ("turn-end", "Hook for a finished turn: records the turn's end."),
    ("compact-start", "Hook for a compaction's start: records when it started."),
    ("command-start", "Hook before a Bash command: records its start."),
    ("command-end", "Hook after a Bash command passed or failed: records its end."),
];

/// Runs the hook or command `args` (the words after the program's name) names, and gives its exit code; None when
/// they name neither, for the caller to open the window or print the help.
pub fn dispatch(args: &[String]) -> Option<i32> {
    // Claude Code runs a hook with a session's folder (usage.rs `run`).
    if let [what, dir] = args {
        if HOOK_COMMANDS.iter().any(|(name, _)| name == what) {
            return Some(usage::run(what, Path::new(dir)));
        }
    }
    // The app, or a GitHub runner, starts the prompt-trimming proxy (proxy.rs `ensure`); it is no command for agents.
    if let [command, rest @ ..] = args {
        if command == PROXY_COMMAND {
            return Some(proxy::serve_cli(rest));
        }
    }
    find_command(args).map(|(command, rest)| (command.run)(rest))
}

/// The word that runs the prompt-trimming proxy (proxy.rs).
pub const PROXY_COMMAND: &str = "proxy";

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn every_command_in_the_table_is_dispatched_with_the_arguments_after_its_name() {
        for c in HARNESS_COMMANDS {
            let args = strings(&[c.name.split(' ').collect::<Vec<_>>(), vec!["a", "b"]].concat());
            let (found, rest) = find_command(&args).unwrap_or_else(|| panic!("{} is not dispatched", c.name));
            assert_eq!((found.name, rest), (c.name, &strings(&["a", "b"])[..]));
        }
    }

    #[test]
    fn no_command_name_starts_another() {
        for a in HARNESS_COMMANDS {
            for b in HARNESS_COMMANDS.iter().filter(|b| b.name != a.name) {
                assert!(!b.name.starts_with(&format!("{} ", a.name)), "{} starts {}", a.name, b.name);
            }
        }
        let mut names: Vec<_> = HARNESS_COMMANDS.iter().map(|c| c.name).collect();
        names.dedup();
        assert_eq!(names.len(), HARNESS_COMMANDS.len());
    }

    #[test]
    fn words_that_are_no_command_find_none() {
        for a in [&[][..], &["queue"], &["queue", "list"], &["secret"], &["timer"], &["code"], &["bogus"], &["statusline", "/tmp"], &["-h"]] {
            assert!(find_command(&strings(a)).is_none(), "{a:?}");
        }
    }

    #[test]
    fn a_usage_error_gives_the_commands_usage_line() {
        assert_eq!(usage("item tick"), "Usage: harness-command item tick <number> \"<box text>\"");
        assert_eq!(usage("worktree"), "Usage: harness-command worktree <branch>");
        assert_eq!(usage("bogus"), "Usage: harness-command bogus");
    }

    #[test]
    fn help_has_a_message_for_every_command() {
        let (agents, app) = (help(false), help(true));
        for c in HARNESS_COMMANDS {
            assert!(!c.about.is_empty() && agents.contains(c.about) && app.contains(c.about), "{}", c.name);
        }
    }

    #[test]
    fn harness_command_next_to_the_app_runs_the_commands_and_the_app_itself_without_it() {
        let folder = std::env::temp_dir().join(format!("harness-command-binary-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let app = folder.join("harness");
        assert_eq!(command_binary(app.clone()), app);
        std::fs::write(folder.join("harness-command"), "").unwrap();
        assert_eq!(command_binary(app), folder.join("harness-command"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn print_gives_0_for_output_and_1_for_an_error() {
        assert_eq!(print(Ok(String::new())), 0);
        assert_eq!(print(Ok("12".into())), 0);
        assert_eq!(print(Err("No.".into())), 1);
    }

    #[test]
    fn a_command_given_the_wrong_arguments_fails_with_its_usage() {
        let fails = |name: &str, args: &[&str]| (HARNESS_COMMANDS.iter().find(|c| c.name == name).unwrap().run)(&strings(args));
        assert_eq!(fails("secret request", &["only-a-name"]), 2);
        assert_eq!(fails("secret done", &[]), 2);
        for name in ["code def", "code refs", "code outline"] {
            assert_eq!(fails(name, &[]), 2, "{name}");
            assert_eq!(fails(name, &["a", "b"]), 2, "{name}");
        }
        for name in ["queue add", "queue cleanup", "item tick", "item open-boxes", "message", "server", "timer add", "timer remove", "timer finding", "run-on-github", "publish-images", "queue move", "item show", "screenshot", "automerge stop", "comment reply", "conversation move"] {
            assert_eq!(fails(name, &[]), 1, "{name}");
        }
        assert_eq!(fails("pr", &["--now"]), 1);
        assert_eq!(fails("coverage", &["--all"]), 1);
        assert_eq!(fails("worktree", &["--now"]), 1);
        assert_eq!(fails("workflow-run", &["--now"]), 1);
        assert_eq!(fails("commands-to-move-to-github", &["0"]), 1);
        assert_eq!(fails("queue projects", &["--all"]), 1);
    }

    #[test]
    fn dispatch_runs_a_command_and_gives_none_for_words_that_name_nothing() {
        assert_eq!(dispatch(&strings(&["secret", "done"])), Some(2));
        assert_eq!(dispatch(&strings(&["server"])), Some(1));
        // A hook takes exactly one folder; with any other count it is no command.
        for a in [&[][..], &["bogus"], &["statusline"], &["statusline", "/tmp", "extra"], &["bogus", "/tmp"]] {
            assert_eq!(dispatch(&strings(a)), None, "{a:?}");
        }
    }

    #[test]
    fn dispatch_gives_the_proxy_command_the_arguments_after_it() {
        for a in [&["proxy", "--port"][..], &["proxy", "--port", "x", "--captures", "/tmp"]] {
            assert_eq!(dispatch(&strings(a)), Some(2), "{a:?}");
        }
    }

    #[test]
    fn secret_done_refuses_a_file_outside_harnesss_secrets_folder() {
        let done = HARNESS_COMMANDS.iter().find(|c| c.name == "secret done").unwrap().run;
        assert_eq!(done(&strings(&["/etc/hosts"])), 1);
        assert!(std::path::Path::new("/etc/hosts").exists());
    }
}
