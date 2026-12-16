use super::*;
use crate::accounts::Kind;
use std::cell::RefCell;
use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;
use std::rc::Rc;

mod screen;
mod send;
mod cloud;
mod assistant;

// Fake tmux: the tests answer tmux calls themselves, so none reaches a tmux server or a cloud.

/// A tmux run that exits with `code` and prints `stdout` and `stderr`.
fn ran(code: i32, stdout: &str, stderr: &str) -> Result<Output, String> {
    Ok(Output { status: ExitStatus::from_raw(code << 8), stdout: stdout.into(), stderr: stderr.into() })
}

fn printed(stdout: &str) -> Result<Output, String> {
    ran(0, stdout, "")
}

/// Answers this thread's tmux calls with `answer`, given each call's arguments joined by spaces; returns the calls made.
fn fake(mut answer: impl FnMut(&str) -> Result<Output, String> + 'static) -> Rc<RefCell<Vec<String>>> {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let log = calls.clone();
    FAKE_TMUX.set(Some(Box::new(move |args: &[&str]| {
        let line = args.join(" ");
        log.borrow_mut().push(line.clone());
        answer(&line)
    })));
    calls
}

fn calls(log: &Rc<RefCell<Vec<String>>>) -> Vec<String> {
    log.borrow().clone()
}

/// A new empty folder named `name` under the temp folder, unique to this test.
fn folder(test: &str, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-tmux-{}-{test}", std::process::id())).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// send

const SHELL: &str = "show-options -gv default-shell";

/// Answers start_cloud's calls: new-session with `new`, the default shell as /bin/zsh, and the rest as done.
fn cloud_tmux(mut new: impl FnMut() -> Result<Output, String> + 'static) -> Rc<RefCell<Vec<String>>> {
    fake(move |line| {
        if line.starts_with("new-session") {
            new()
        } else if line == SHELL {
            printed("/bin/zsh\n")
        } else {
            printed("")
        }
    })
}

/// The lines that mark DeepSeek's variables for removal from session `session`'s next pane, as a Claude login sends.
fn no_deepseek(session: &str) -> String {
    let vars = ["ANTHROPIC_BASE_URL", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_DEFAULT_FABLE_MODEL", "ANTHROPIC_DEFAULT_OPUS_MODEL", "ANTHROPIC_DEFAULT_SONNET_MODEL", "ANTHROPIC_DEFAULT_HAIKU_MODEL", "CLAUDE_CODE_SUBAGENT_MODEL", "HARNESS_ACCOUNT_KIND"];
    vars.map(|v| format!("set-environment -r -t '={session}' {v}\n")).concat()
}

const STARTED: &str = "show-options -qv -t =harness-dev-assistant: @harness-assistant-start";
const MARK: &str = "set-option -t =harness-dev-assistant: @harness-assistant-start start-2";
const PANES: &str = "list-panes -s -t =harness-dev-assistant -F #{pane_id}";

/// The line that gives session `session` the PATH of this test process, as `set_account` sends.
fn path_line(session: &str) -> String {
    format!("set-environment -t '={session}' PATH '{}'\n", std::env::var("PATH").unwrap())
}

/// The commands `set_account` sends for the assistant: the main login, no token.
fn main_account() -> String {
    let set = "set-environment -t '=harness-dev-assistant'";
    format!(
        "source-file - {set} HARNESS_ACCOUNT '@main'\n{}{set} CLAUDE_CODE_AUTO_COMPACT_WINDOW 150000\n{set} CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS 100000\nset-environment -r -t '=harness-dev-assistant' CLAUDE_CODE_OAUTH_TOKEN\n{}",
        path_line("harness-dev-assistant"),
        no_deepseek("harness-dev-assistant")
    )
}

/// Answers the assistant's calls: `sessions` listed, the start option as `started`, panes %12, %3 and %7, the default
/// shell as /bin/zsh, and `fail` (a call's start) refused with "refused".
fn assistant_tmux(sessions: &'static str, started: &'static str, fail: &'static str) -> Rc<RefCell<Vec<String>>> {
    fake(move |line| match line {
        l if !fail.is_empty() && l.starts_with(fail) => ran(1, "", "refused"),
        l if l.starts_with("list-sessions") => printed(sessions),
        STARTED => printed(started),
        PANES => printed("%12\n%3\nx\n%7\n"),
        SHELL => printed("/bin/zsh"),
        _ => printed(""),
    })
}
