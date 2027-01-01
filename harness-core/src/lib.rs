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

/// Harness's own folder under `home`: the working trees, their caches, the projects' folders and the agents' temporary
/// files. A debug build has its own, as its database does not know what the installed app's agents hold there.
pub fn harness_folder(home: &Path) -> PathBuf {
    home.join(if cfg!(debug_assertions) { "harness-harness-dev" } else { "harness-harness" })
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
        usage: "secret request <name> \"<why it is needed>\"",
        about: "Ask the user for a secret, never in the chat; prints the path of a file that holds it. Use only that path, inside commands, as in --file <path> or \"$(cat <path>)\", and never print the value. If the app is still unreachable, ask the user to restart Harness.",
        run: secrets::request,
    },
    HarnessCommand { name: "secret done", usage: "secret done <path>", about: "Delete that file when you are done with it.", run: secrets::done },
    HarnessCommand {
        name: "queue add",
        usage: "queue add <file>",
        about: "Add the file's text to this conversation's project's queue, where it is triaged.",
        run: |a| print(cli::queue_add(a).map(|id| id.to_string())),
    },
    HarnessCommand {
        name: "queue cleanup",
        usage: "queue cleanup <file>",
        about: "Add the file's text to this project's queue as a chore.",
        run: |a| print(cli::queue_cleanup(a).map(|id| id.to_string())),
    },
    HarnessCommand {
        name: "queue move",
        usage: "queue move <number> <project name or id>",
        about: "Move queue item <number> to another project's queue.",
        run: |a| print(cli::queue_move(a)),
    },
    HarnessCommand {
        name: "conversation move",
        usage: "conversation move <project name or id>",
        about: "Move this conversation to another project: Harness starts a new conversation there that picks up from this one, and ends this one.",
        run: |a| print(cli::conversation_move(a)),
    },
    HarnessCommand {
        name: "queue projects",
        usage: "queue projects",
        about: "List the projects that are not archived: id, name and the paths of their project contexts.",
        run: |a| print(cli::queue_projects(a)),
    },
    HarnessCommand {
        name: "timer add",
        usage: "timer add \"<cron>\" <prompt file> [--github <owner/name>] [--secret <NAME>]...",
        about: "Add a timer to this project: each time the 5-field cron string <cron> matches (local time; \"0 * * * *\" is every hour, on the hour), Harness starts a conversation in the project with the file's text. Prints the timer's number. With --github, GitHub Actions fires it in that repository, also while this Mac is off, and its findings are issues there: the Harness app opens a pull request for it. --secret names a secret of that repository its runs may read.",
        run: |a| print(cli::timer_add(a)),
    },
    HarnessCommand {
        name: "timer remove",
        usage: "timer remove <timer>",
        about: "Remove timer <timer> with its findings; one on GitHub once the pull request the Harness app opens for it is merged.",
        run: |a| print(cli::timer_remove(a)),
    },
    HarnessCommand {
        name: "timer finding",
        usage: "timer finding <file>",
        about: "In a conversation a timer started: record the file's text as one finding of this run. Run it once per issue.",
        run: |a| print(cli::timer_finding(a)),
    },
    HarnessCommand {
        name: "item tick",
        usage: "item tick <number> \"<box text>\"",
        about: "Tick the one box in queue item <number>'s brief whose text matches.",
        run: |a| print(cli::item_tick(a).map(|()| String::new())),
    },
    HarnessCommand {
        name: "item open-boxes",
        usage: "item open-boxes <number>",
        about: "Print each unticked box of queue item <number>'s brief, one per line, as the text `item tick` takes; says so when none is open. It only reads.",
        run: |a| print(cli::item_open_boxes(a)),
    },
    HarnessCommand {
        name: "item show",
        usage: "item show <number> [--history] [--transcript]",
        about: "Print queue item or conversation <number>, of any project, also a finished or archived one: its title, project, state, pull request, text, brief and report. --history adds its notes and renames; --transcript adds what was said in each of its sessions, without the tool calls. It only reads. Use it instead of sqlite3 or Claude's session files.",
        run: |a| print(cli::item_show(a)),
    },
    HarnessCommand {
        name: "message",
        usage: "message <number> \"<text>\"",
        about: "Post <text> into conversation <number> as if the user had typed it.",
        run: |a| print(cli::message_cli(a)),
    },
    HarnessCommand {
        name: "automerge stop",
        usage: "automerge stop \"<why>\"",
        about: "Turn off automerge for the item you work on, and GitHub's auto-merge on its pull request, when you have a new question for the user: the queue shows <why> with the item, and only the user turns automerge on again. On an item without automerge it changes nothing and says so.",
        run: |a| print(cli::automerge_stop(a)),
    },
    HarnessCommand {
        name: "comment reply",
        usage: "comment reply <reply id> \"<text>\" [--resolve]",
        about: "Reply with <text> to a comment on your pull request, using the reply id Harness gave with it, and print the reply's link. Harness marks the reply so it does not take it for a new comment. With --resolve, also resolve the comment's thread: only for one you fixed. A review or conversation comment has no thread; the reply is a new comment that links to it.",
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
        about: "Run this working tree's checks from .github/workflows/check.yml at once, plus cargo clippy when that file does not run it, after npm ci when node_modules is out of date. Prints one line per step and the error lines of each failed one; --rust or --ui runs one side only. Where `npm test` is `vitest run`, only the tests that import a file changed since the default branch run; --all runs every test. For an agent, a step that a GitHub workflow accepts runs there, not here, on the pushed commit, so commit and push first: the check starts it as run-on-github does, and says so when it could not. One working tree on this Mac runs its checks at a time: another waits up to 5 minutes for its turn, then stops without checking anything and says to run it again. Do not pipe it to tail, which hides its progress.",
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
        about: "Print which commands agents ran on this Mac in the last day, or the last <days>, would be better run on GitHub, with what they cost here and the time they would take there.",
        run: |a| print(commands_for_github::commands_to_move_cli(a)),
    },
    HarnessCommand {
        name: "worktree",
        usage: "worktree <branch>",
        about: "Take a working tree of this repository with <branch> checked out and print its path, trying every 10 seconds for 2 minutes while every tree is in use. A queue worker leaves out <branch> and gets its folder, branch and report file: run it before anything else, after being idle, and when the folder is gone; it restores your uncommitted files. If it gives up, run it again, which keeps your place in the line. If it says the disk is nearly full, tell the user.",
        run: |a| print(cli::worktree_cli(a)),
    },
    HarnessCommand {
        name: "pr",
        usage: "pr [--wait]",
        about: "Use this instead of gh pr checks, gh run or a sleep loop. Shows this working tree's branch: its pull request's number, state and merge state, how far it is ahead of and behind origin/<base> (fetching first), each check's result, and the failing lines of each failed job's log. With --wait, first wait quietly until no check is running (at most 30 minutes).",
        run: |a| print(pr::pr_cli(a)),
    },
    HarnessCommand {
        name: "workflow-run",
        usage: "workflow-run [<run id> | --branch <branch>] [--repository <owner/name>] [--wait]",
        about: "Use this instead of gh run for a run that is not one of the pull request's checks. Shows a GitHub Actions run: its workflow, commit and state, each job's result, and the failing lines of each failed job's log. With --branch, show the newest run of each workflow on that branch, such as a release on main after a merge; with neither, those of the branch checked out here. --repository names another repository than this folder's. With --wait, first wait quietly until the runs have ended (at most 30 minutes), also for ones GitHub is about to start.",
        run: |a| print(workflow_run::workflow_run_cli(a)),
    },
    HarnessCommand {
        name: "screenshot",
        usage: "screenshot <url> <file> [--phone] [--click \"<button text>\"]",
        about: "Save a picture of the page at <url> to <file> (.png or .jpg) and print the page's console errors, in a headless browser, so no window opens: at desktop size, or phone size with --phone, after pressing the button with the --click text. Write a browser script only for more steps than that. The repository needs no Playwright: the first run installs a copy in Harness's own folder.",
        run: |a| print(screenshot::screenshot_cli(a)),
    },
    HarnessCommand {
        name: "publish-images",
        usage: "publish-images <file>...",
        about: "Put pictures (.png, .jpg, .gif or .webp, at most 10 MB each) on the pr-images branch of this folder's GitHub repository, never on the branch checked out here, and print the Markdown that shows them in a pull request's description. Everyone who can read the repository can see them, so they may hold no secrets and no private data.",
        run: |a| print(publish_images::publish_images_cli(a)),
    },
    HarnessCommand {
        name: "coverage",
        usage: "coverage",
        about: "Measure the coverage of the files this branch's pull request changed, before and after, and write it as a Coverage section with a File | Before | After | Change table into the pull request's description: it replaces that section, or adds it when there is none, and leaves the rest alone. It runs the coverage commands CLAUDE.md names, cargo llvm-cov --workspace for a Cargo project and npm run coverage for a coverage script in package.json, each only when its kind of file changed: on GitHub where a workflow accepts it, otherwise here, on the branch and on the commit it starts from. It installs no tool: without one, the section says coverage was not measured and why. Commit and push first. It waits for the runs, which can take half an hour, so run it in the background.",
        run: |a| print(pull_request_coverage::coverage_cli(a)),
    },
    HarnessCommand {
        name: "code def",
        usage: "code def <name>",
        about: "Use the code commands instead of grep and sed on files in the languages named here. Prints each definition of <name> (a function, method, type, constant or component; Foo::bar or Foo.bar for bar in Foo or defined on Foo) in the Rust, TypeScript, TSX, JavaScript, Python, Go, Java, Kotlin, C, C++, C#, Ruby, PHP, Swift and shell files under this folder: its path and line range, then its doc comments and whole body with line numbers.",
        run: code::def_cli,
    },
    HarnessCommand {
        name: "code refs",
        usage: "code refs <name>",
        about: "List each line in the Rust, TypeScript, TSX, JavaScript, Python, Go, Java, Kotlin, C, C++, C#, Ruby, PHP, Swift and shell files under this folder that uses <name>, other than its definitions: path:line, the definition it is in, and the line.",
        run: code::refs_cli,
    },
    HarnessCommand {
        name: "code outline",
        usage: "code outline <file>",
        about: "List the definitions in <file>, nested, with their line ranges. It reads Rust, TypeScript, TSX, JavaScript, Python, Go, Java, Kotlin, C, C++, C#, Ruby, PHP, Swift and shell files.",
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

/// What an agent needs to know about running the commands that no single command's text says.
const COMMAND_NOTES: &str = "\
Give worktree, check and secret request a 10-minute Bash timeout. Run pr --wait and workflow-run --wait with run_in_background and end your turn.
If a command says \"Could not open\" or cannot reach the Harness app, retry it with the Bash sandbox off.";

/// What `--help` prints: every command in `HARNESS_COMMANDS` with what it does. `opens_app` says whether the binary
/// opens the Harness app when given no command, as the app does and `harness-command` does not. Agents get the help of
/// `harness-command` in their prompt (queue/command_help.rs), so it has notes for them and leaves out the hooks.
pub fn help(opens_app: bool) -> String {
    let line = |usage: &str, about: &str| format!("  {usage}\n      {about}\n");
    let commands: String = HARNESS_COMMANDS.iter().map(|c| line(c.usage, c.about)).collect();
    let commands = commands + &line("-h, --help", "Show this text.");
    if !opens_app {
        return format!("Usage: harness-command <command>\n\n{COMMAND_NOTES}\n\nCommands:\n{commands}");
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
    fn help_lists_every_command_with_what_it_does_on_the_next_line() {
        for text in [help(false), help(true)] {
            for c in HARNESS_COMMANDS {
                assert!(text.contains(&format!("\n  {}\n      {}\n", c.usage, c.about)), "{}", c.usage);
            }
            assert!(text.contains("\n  -h, --help\n      Show this text.\n"));
        }
    }

    #[test]
    fn only_the_agents_help_has_notes_and_only_the_apps_lists_the_hooks() {
        let (agents, app) = (help(false), help(true));
        assert!(agents.starts_with("Usage: harness-command <command>\n\nGive worktree, check"));
        assert!(app.starts_with("Usage: harness [command]\n\nWith no command, opens the Harness app. Commands:\n"));
        assert!(!app.contains(COMMAND_NOTES) && !agents.contains("opens the Harness app"));
        for (name, about) in HOOK_COMMANDS {
            let line = format!("\n  {name} <dir>\n      {about}\n");
            assert!(app.contains(&line) && !agents.contains(&line), "{name}");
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
        for name in ["queue add", "queue cleanup", "item tick", "item open-boxes", "message", "server", "timer add", "timer remove", "timer finding", "run-on-github", "publish-images", "queue move", "item show", "screenshot", "automerge stop", "comment reply"] {
            assert_eq!(fails(name, &[]), 1, "{name}");
        }
        assert_eq!(fails("pr", &["--now"]), 1);
        assert_eq!(fails("coverage", &["--all"]), 1);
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
