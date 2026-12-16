use super::*;
use crate::accounts::Kind;

#[test]
fn a_running_shell_command_is_read_from_the_screen() {
    let lines = |s: &str| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect::<Vec<_>>();
    // Running: the call's ⎿ line, which may wrap, sits just above Claude Code's busy line.
    let screen = "⏺ Run the tests\n  ⎿  $ cargo test --all-features -- --nocapture --test-threads 1 \n     sessions::tests…\n\n✶ Burrowing… (6m 51s · ↓ 18.5k tokens)\n───\n❯";
    assert_eq!(running(&lines(screen)).as_deref(), Some("cargo test --all-features -- --nocapture --test-threads 1"));
    // Finished calls collapse; a busy line under the agent's own text, or none at all, means no call is running.
    assert_eq!(running(&lines("  Ran 1 shell command\n\n✶ Burrowing… (6m 51s)\n❯")), None);
    assert_eq!(running(&lines("⏺ I am done.\n  ⎿  $ ls\n❯")), None);
    assert_eq!(running(&lines("⏺ A thought… (with a bracket)\n❯")), None);
}

#[test]
fn the_add_directory_dialog_counts_as_a_prompt() {
    // Claude Code's dialog shows its two choices without numbers.
    let screen = "Adding a new directory: ~/harness-harness/projects/demo\n\
        This session hasn't worked here before. Is this a directory you created or one you trust?\n\
        Claude Code'll be able to read, edit, and execute files here.\n\
        Security guide\n\
        ❯ No, leave it out\n\
        Yes, add it\n\
        Enter to confirm · Esc to cancel";
    assert!(prompting_lines(&screen.lines().map(|l| l.trim().to_string()).collect::<Vec<_>>()));
    assert!(!prompting_lines(&["❯ fix the build".to_string(), "? for shortcuts".to_string()]));
    // The same dialog for a new working tree, as Claude Code 2.1 shows it, ending in "Esc to exit".
    let screen = "Adding a new directory:\n\
        /Users/will/harness-harness/worktrees/harness-harness/q3-show-a-bug-or-feature-badge-on-each-que\n\
        This session hasn't worked here before. Is this a directory you created or one you trust?\n\
        Claude Code'll be able to read, edit, and execute files here. Its skills, commands, and\n\
        ❯ No, leave it out\n\
        Yes, add it\n\
        Esc to exit";
    assert!(prompting_lines(&screen.lines().map(|l| l.trim().to_string()).collect::<Vec<_>>()));
}

#[test]
fn a_dialog_with_unnumbered_choices_counts_as_a_prompt() {
    let screen = "Judge whether pull request #312 may merge by itself: Show an automerge icon\n\
        on queue items Fable rates as safe to merge automatically\n\
        ────────────────────────────────────────────────────────────────────────────────\n\
        Fable now runs on usage credits\n\
        Fable was included in Pro as a promotion until November 16, and now runs on\n\
        your usage credits. If you continue, Fable will use credits without asking\n\
        again.\n\
        Learn more: https://support.claude.com/en/articles/12429409-extra-usage-for-\n\
        paid-claude-plans\n\
        ❯ Switch to Sonnet 5.5 and continue\n\
        Continue with usage credits\n\
        Enter to confirm · Esc to cancel";
    let lines: Vec<String> = screen.lines().map(|l| l.trim().to_string()).collect();
    assert!(prompting_lines(&lines));
    let (text, choices, selected) = dialog(&lines).unwrap();
    assert!(text.starts_with("Fable now runs on usage credits\n"), "{text}");
    assert_eq!(choices, ["Switch to Sonnet 5.5 and continue", "Continue with usage credits"]);
    assert_eq!(selected, 0);
}

#[test]
fn the_input_box_at_the_usage_limit_is_not_a_prompt() {
    // Rebuilt from a screenshot of a session at its usage limit: an echoed message, then the empty input box.
    let screen = "⎿  You've hit your 5-hour limit · resets 12:20pm (America/Vancouver)\n\
        :: Usage limit reached · set to continue automatically at 12:20pm\n\
        ❯ what about now?\n\
        :: Usage limit reached again · set to continue automatically at 12:20pm\n\
        ⎿  You've hit your 5-hour limit · resets 12:20pm (America/Vancouver)\n\
        ⎿  You've hit your 5-hour limit · resets 4am (UTC)\n\
        ──────────────────────────────────────────────── coder ─\n\
        ❯ \n\
        ────────────────────────────────────────────────────────\n\
        ⚠ Usage limit reached · limit resets 12:20pm\n\
        Esc to cancel";
    let lines: Vec<String> = screen.lines().map(|l| l.trim().to_string()).collect();
    assert!(!prompting_lines(&lines));
    assert!(dialog(&lines).is_none());
}

#[test]
fn trusting_the_worktrees_folder_keeps_the_rest_of_the_config() {
    let config = serde_json::json!({"numStartups": 3, "projects": {"/w": {"allowedTools": ["Read"]}}});
    let out = trusted(config, "/w").unwrap();
    assert_eq!(out, serde_json::json!({"numStartups": 3, "projects": {"/w": {"allowedTools": ["Read"], "hasTrustDialogAccepted": true}}}));
    assert_eq!(trusted(out, "/w"), None);
    assert_eq!(trusted(serde_json::json!({}), "/w"), Some(serde_json::json!({"projects": {"/w": {"hasTrustDialogAccepted": true}}})));
}

#[test]
fn a_pane_command_runs_claude_in_the_login_shell_and_keeps_the_shell_after() {
    // A long command goes to the shell as an argument, never typed into the terminal, which drops input past
    // 1024 bytes before the shell reads it.
    let command = format!("claude --add-dir '{}'", "x".repeat(2000));
    assert_eq!(
        pane_command("/bin/zsh", &command),
        ["/bin/zsh", "-l", "-i", "-c", &format!("{command}; exec '/bin/zsh' -l")]
    );
}

// Fake tmux: every test below answers tmux calls itself, so none reaches a tmux server or a cloud.

use std::cell::RefCell;
use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;
use std::rc::Rc;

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

#[test]
fn send_gives_a_json_agent_its_message_and_types_nothing() {
    let log = fake(|_| printed(""));
    assert_eq!(send("json:Not A Name", &[], "hi"), Err("This agent is no longer running.".into()));
    assert!(calls(&log).is_empty());
}

#[test]
fn send_refuses_a_pane_that_is_not_in_tmux() {
    let log = fake(|_| printed(""));
    assert_eq!(send("queue-item-3", &[], "hi"), Err("This session is not running in tmux.".into()));
    assert!(calls(&log).is_empty());
}

#[test]
fn send_pastes_the_text_then_presses_enter() {
    let log = fake(|_| printed(""));
    assert_eq!(send("%3", &[], "two\nlines"), Ok(()));
    assert_eq!(
        calls(&log),
        ["set-buffer -b harness-send -- two\nlines", "paste-buffer -p -d -b harness-send -t %3", "send-keys -t %3 Enter"]
    );
}

#[test]
fn send_auto_pastes_the_horse_then_the_text() {
    let log = fake(|_| printed(""));
    assert_eq!(send_auto("%3", &[], "two\nlines"), Ok(()));
    assert_eq!(
        calls(&log),
        ["set-buffer -b harness-send -- 🐴 two\nlines", "paste-buffer -p -d -b harness-send -t %3", "send-keys -t %3 Enter"]
    );
}

#[test]
fn send_with_no_text_only_presses_enter() {
    let log = fake(|_| printed(""));
    assert_eq!(send("%3", &[], ""), Ok(()));
    assert_eq!(calls(&log), ["send-keys -t %3 Enter"]);
}

#[test]
fn send_pastes_each_image_and_waits_for_its_marker_before_the_text() {
    // Two markers are on the screen before; the third shows on the second look after the paste.
    let mut screens = vec!["[Image #1] [Image #2]\n❯", "[Image #1] [Image #2]\n❯", "[Image #1] [Image #2]\n[Image #3]\n❯"].into_iter();
    let log = fake(move |line| if line.starts_with("capture-pane") { printed(screens.next().unwrap()) } else { printed("") });
    assert_eq!(send("%3", &["/tmp/a.png".into()], "look"), Ok(()));
    assert_eq!(
        calls(&log),
        [
            "capture-pane -p -t %3",
            "set-buffer -b harness-send -- /tmp/a.png",
            "paste-buffer -p -d -b harness-send -t %3",
            "send-keys -t %3 -l  ",
            "capture-pane -p -t %3",
            "capture-pane -p -t %3",
            "set-buffer -b harness-send -- look",
            "paste-buffer -p -d -b harness-send -t %3",
            "send-keys -t %3 Enter",
        ]
    );
}

#[test]
fn send_pastes_every_image_before_looking_for_their_markers() {
    let mut screens = vec!["❯", "[Image #1]\n❯", "[Image #1]\n[Image #2]\n❯"].into_iter();
    let log = fake(move |line| if line.starts_with("capture-pane") { printed(screens.next().unwrap()) } else { printed("") });
    assert_eq!(send("%3", &["/a.png".into(), "/b.png".into()], ""), Ok(()));
    let calls = calls(&log);
    assert_eq!(calls.iter().filter(|c| c.starts_with("set-buffer")).collect::<Vec<_>>(), ["set-buffer -b harness-send -- /a.png", "set-buffer -b harness-send -- /b.png"]);
    assert_eq!(calls.iter().filter(|c| c.starts_with("capture-pane")).count(), 3);
    assert_eq!(calls.last().unwrap(), "send-keys -t %3 Enter");
}

#[test]
fn send_presses_enter_after_5_seconds_when_no_marker_shows() {
    let log = fake(|line| if line.starts_with("capture-pane") { printed("❯") } else { printed("") });
    let started = std::time::Instant::now();
    assert_eq!(send("%3", &["/a.png".into()], "x"), Ok(()));
    let took = started.elapsed();
    assert!(took >= std::time::Duration::from_secs(5) && took < std::time::Duration::from_secs(7), "{took:?}");
    assert_eq!(calls(&log).last().unwrap(), "send-keys -t %3 Enter");
}

#[test]
fn send_stops_when_the_screen_cannot_be_read() {
    let log = fake(|line| if line.starts_with("capture-pane") { ran(1, "", "") } else { printed("") });
    assert_eq!(send("%3", &["/a.png".into()], "x"), Err("The terminal has closed.".into()));
    assert_eq!(calls(&log), ["capture-pane -p -t %3"]);
}

#[test]
fn send_stops_when_the_screen_cannot_be_read_while_waiting() {
    let mut screens = vec![printed("❯"), ran(1, "", "")].into_iter();
    let log = fake(move |line| if line.starts_with("capture-pane") { screens.next().unwrap() } else { printed("") });
    assert_eq!(send("%3", &["/a.png".into()], "x"), Err("The terminal has closed.".into()));
    assert_eq!(calls(&log).len(), 5);
}

#[test]
fn send_stops_at_the_first_paste_tmux_refuses() {
    let log = fake(|line| if line.starts_with("set-buffer") { ran(1, "", "no space\nmore") } else { printed("") });
    assert_eq!(send("%3", &[], "x"), Err("no space".into()));
    assert_eq!(calls(&log).len(), 1);
    let log = fake(|line| if line.starts_with("set-buffer") { ran(1, "", "no space") } else { printed("❯") });
    assert_eq!(send("%3", &["/a.png".into()], "x"), Err("no space".into()));
    assert_eq!(calls(&log).len(), 2);
}

#[test]
fn send_stops_when_the_space_after_an_image_is_refused() {
    let log = fake(|line| if line.starts_with("send-keys") { ran(1, "", "pane gone") } else { printed("❯") });
    assert_eq!(send("%3", &["/a.png".into(), "/b.png".into()], "x"), Err("pane gone".into()));
    assert_eq!(calls(&log).len(), 4);
}

#[test]
fn send_reports_a_refused_enter() {
    let log = fake(|line| if line.starts_with("send-keys") { ran(1, "", "") } else { printed("") });
    assert_eq!(send("%3", &[], ""), Err("tmux refused the command.".into()));
    assert_eq!(calls(&log).len(), 1);
}

// start_cloud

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

#[test]
fn start_worker_on_deepseek_sets_deepseeks_variables_and_removes_claudes() {
    let log = fake(|line| if line.starts_with("display-message") { printed("%41\n") } else { printed("/bin/zsh\n") });
    let dir = folder("worker-deepseek", "p");
    let login = Login::new("ds", Kind::DeepSeek, Some("key-1"));
    assert_eq!(start_worker("queue-item-7", dir.to_str().unwrap(), &login, "exec claude --model fable"), Ok("%41".into()));
    let calls = calls(&log);
    let session = "harness-dev-queue-item-7";
    let (set, unset) = (format!("set-environment -t '={session}'"), format!("set-environment -r -t '={session}'"));
    assert_eq!(
        calls[2],
        format!(
            "source-file - {set} HARNESS_ACCOUNT 'ds'\n{set} CLAUDE_CODE_AUTO_COMPACT_WINDOW 150000\n{set} CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS 100000\n\
             {set} ANTHROPIC_BASE_URL 'https://api.deepseek.com/anthropic'\n{set} ANTHROPIC_AUTH_TOKEN 'key-1'\n\
             {set} ANTHROPIC_DEFAULT_FABLE_MODEL 'deepseek-v4-pro'\n{set} ANTHROPIC_DEFAULT_OPUS_MODEL 'deepseek-v4-pro'\n\
             {set} ANTHROPIC_DEFAULT_SONNET_MODEL 'deepseek-flash'\n{set} ANTHROPIC_DEFAULT_HAIKU_MODEL 'deepseek-flash'\n\
             {set} CLAUDE_CODE_SUBAGENT_MODEL 'deepseek-flash'\n{set} HARNESS_ACCOUNT_KIND 'deepseek'\n\
             {unset} CLAUDE_CODE_OAUTH_TOKEN\n{unset} ANTHROPIC_API_KEY\n{unset} ANTHROPIC_MODEL\n"
        )
    );
    // The key is only on tmux's stdin, never on a command line.
    assert!(calls.iter().filter(|c| !c.starts_with("source-file")).all(|c| !c.contains("key-1")), "{calls:?}");
}

#[test]
fn start_cloud_refuses_empty_text_and_an_option() {
    let log = cloud_tmux(|| printed(""));
    let dir = folder("cloud-refuse", "p");
    let dir = dir.to_str().unwrap();
    assert_eq!(start_cloud(dir, " \n ", &Login::main()), Err("Paste a cloud session's address, or type a task to start a new one.".into()));
    assert_eq!(start_cloud(dir, " -h", &Login::main()), Err("The text cannot start with \"-\".".into()));
    assert_eq!(start_cloud("/no/such/harness/folder", "task", &Login::main()), Err("This folder no longer exists.".into()));
    assert!(calls(&log).is_empty());
}

#[test]
fn start_cloud_starts_a_new_cloud_session_on_a_task() {
    let log = cloud_tmux(|| printed(""));
    let dir = folder("cloud-task", "my.proj:1");
    let path = dir.to_str().unwrap();
    assert_eq!(start_cloud(path, "  fix it's bug  ", &Login::new("work", Kind::Claude, Some("tok"))), Ok("harness-dev-cloud-my-proj-1".into()));
    let set = "set-environment -t '=harness-dev-cloud-my-proj-1'";
    assert_eq!(
        calls(&log),
        [
            format!("new-session -d -s harness-dev-cloud-my-proj-1 -c {path}"),
            SHELL.to_string(),
            format!(
                "source-file - {set} HARNESS_ACCOUNT 'work'\n{set} CLAUDE_CODE_AUTO_COMPACT_WINDOW 150000\n{set} CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS 100000\n{set} CLAUDE_CODE_OAUTH_TOKEN 'tok'\n{}",
                no_deepseek("harness-dev-cloud-my-proj-1")
            ),
            "respawn-pane -k -t =harness-dev-cloud-my-proj-1: /bin/zsh -l -i -c claude --cloud 'fix it'\\''s bug'; exec '/bin/zsh' -l".to_string(),
        ]
    );
}

#[test]
fn start_cloud_teleports_to_an_existing_cloud_session() {
    let log = cloud_tmux(|| printed(""));
    let dir = folder("cloud-teleport", "p");
    let path = dir.to_str().unwrap();
    assert_eq!(start_cloud(path, "https://claude.ai/code/session_ab12?x=1", &Login::main()), Ok("harness-dev-cloud-p".into()));
    let calls = calls(&log);
    let unset = format!("set-environment -r -t '=harness-dev-cloud-p' CLAUDE_CODE_OAUTH_TOKEN\n{}", no_deepseek("harness-dev-cloud-p"));
    assert!(calls[2].ends_with(&unset), "{}", calls[2]);
    assert_eq!(calls[3], "respawn-pane -k -t =harness-dev-cloud-p: /bin/zsh -l -i -c claude --teleport 'session_ab12'; exec '/bin/zsh' -l");
}

#[test]
fn start_cloud_numbers_the_name_when_it_is_taken() {
    let mut taken = 2;
    let log = cloud_tmux(move || {
        taken -= 1;
        if taken >= 0 { ran(1, "", "duplicate session: x") } else { printed("") }
    });
    let dir = folder("cloud-taken", "p");
    let path = dir.to_str().unwrap();
    assert_eq!(start_cloud(path, "task", &Login::main()), Ok("harness-dev-cloud-p-3".into()));
    let news: Vec<String> = calls(&log).into_iter().filter(|c| c.starts_with("new-session")).collect();
    assert_eq!(news, [1, 2, 3].map(|i| format!("new-session -d -s harness-dev-cloud-p{} -c {path}", if i == 1 { String::new() } else { format!("-{i}") })));
}

#[test]
fn start_cloud_gives_up_after_99_taken_names() {
    let log = cloud_tmux(|| ran(1, "", "duplicate session: x"));
    let dir = folder("cloud-full", "p");
    assert_eq!(
        start_cloud(dir.to_str().unwrap(), "task", &Login::main()),
        Err("tmux sessions harness-dev-cloud-p to harness-dev-cloud-p-99 all exist already.".into())
    );
    assert_eq!(calls(&log).len(), 99);
    assert!(calls(&log)[98].starts_with("new-session -d -s harness-dev-cloud-p-99 "));
}

#[test]
fn start_cloud_reports_tmux_refusing_a_new_session() {
    let dir = folder("cloud-refused", "p");
    let path = dir.to_str().unwrap();
    let log = cloud_tmux(|| ran(1, "", "  server exited  \nmore"));
    assert_eq!(start_cloud(path, "task", &Login::main()), Err("server exited".into()));
    assert_eq!(calls(&log).len(), 1);
    cloud_tmux(|| ran(1, "", ""));
    assert_eq!(start_cloud(path, "task", &Login::main()), Err("tmux could not start a session.".into()));
    cloud_tmux(|| Err("`tmux` is not installed or not on the app's PATH.".into()));
    assert_eq!(start_cloud(path, "task", &Login::main()), Err("`tmux` is not installed or not on the app's PATH.".into()));
}

#[test]
fn start_cloud_ends_the_session_when_the_account_cannot_be_set() {
    let log = fake(|line| if line.starts_with("source-file") { ran(1, "", "") } else { printed("") });
    let dir = folder("cloud-account", "p");
    assert_eq!(
        start_cloud(dir.to_str().unwrap(), "task", &Login::main()),
        Err("Could not give the session the account: tmux refused the command.".into())
    );
    let calls = calls(&log);
    assert_eq!(calls.len(), 4);
    assert_eq!(calls[3], "kill-session -t =harness-dev-cloud-p");
}

#[test]
fn start_cloud_ends_the_session_when_the_command_cannot_start() {
    let log = fake(|line| if line.starts_with("respawn-pane") { ran(1, "", "bad shell") } else { printed("") });
    let dir = folder("cloud-respawn", "p");
    assert_eq!(start_cloud(dir.to_str().unwrap(), "task", &Login::main()), Err("bad shell".into()));
    let calls = calls(&log);
    // tmux printed no default shell, so /bin/sh runs the command.
    assert!(calls[3].starts_with("respawn-pane -k -t =harness-dev-cloud-p: /bin/sh -l -i -c "), "{}", calls[3]);
    assert_eq!(calls[4..], ["kill-session -t =harness-dev-cloud-p"]);
}

// assistant

const STARTED: &str = "show-options -qv -t =harness-dev-assistant: @harness-assistant-start";
const MARK: &str = "set-option -t =harness-dev-assistant: @harness-assistant-start start-2";
const PANES: &str = "list-panes -s -t =harness-dev-assistant -F #{pane_id}";

/// The commands `set_account` sends for the assistant: the main login, no token.
fn main_account() -> String {
    let set = "set-environment -t '=harness-dev-assistant'";
    format!(
        "source-file - {set} HARNESS_ACCOUNT '@main'\n{set} CLAUDE_CODE_AUTO_COMPACT_WINDOW 150000\n{set} CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS 100000\nset-environment -r -t '=harness-dev-assistant' CLAUDE_CODE_OAUTH_TOKEN\n{}",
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

#[test]
fn assistant_already_running_since_this_start_is_left_alone() {
    let log = assistant_tmux("other\nharness-dev-assistant\n", "start-2\n", "");
    assert_eq!(assistant("/f", "start-2", "claude"), Ok(()));
    assert_eq!(calls(&log), ["list-sessions -F #{session_name}", STARTED]);
}

#[test]
fn assistant_refuses_a_session_of_its_name_that_harness_did_not_start() {
    let log = assistant_tmux("harness-dev-assistant\n", " \n", "");
    assert_eq!(
        assistant("/f", "start-2", "claude"),
        Err("A tmux session named harness-dev-assistant, not started by Harness, is in the way. End it, then try again.".into())
    );
    assert_eq!(calls(&log).len(), 2);
}

#[test]
fn assistant_from_an_earlier_start_continues_in_its_first_pane() {
    let log = assistant_tmux("harness-dev-assistant\n", "start-1\n", "");
    assert_eq!(assistant("/f", "start-2", "claude --x"), Ok(()));
    assert_eq!(
        calls(&log),
        [
            "list-sessions -F #{session_name}".to_string(),
            STARTED.into(),
            main_account(),
            PANES.into(),
            SHELL.into(),
            "respawn-pane -k -t %3 /bin/zsh -l -i -c claude --x --continue; exec '/bin/zsh' -l".into(),
            MARK.into(),
        ]
    );
}

#[test]
fn assistant_starts_a_new_session_when_none_runs() {
    // The release build's assistant is not this build's.
    let log = assistant_tmux("harness-assistant\n", "", "");
    assert_eq!(assistant("/f", "start-2", "claude --x"), Ok(()));
    assert_eq!(
        calls(&log),
        [
            "list-sessions -F #{session_name}".to_string(),
            "new-session -d -s harness-dev-assistant -c /f".into(),
            main_account(),
            PANES.into(),
            SHELL.into(),
            "respawn-pane -k -t %3 /bin/zsh -l -i -c claude --x; exec '/bin/zsh' -l".into(),
            MARK.into(),
        ]
    );
}

#[test]
fn assistant_with_no_tmux_server_starts_a_new_session() {
    let log = assistant_tmux("", "", "list-sessions");
    assert_eq!(assistant("/f", "start-2", "claude"), Ok(()));
    assert_eq!(calls(&log)[1], "new-session -d -s harness-dev-assistant -c /f");
}

#[test]
fn assistant_reports_a_new_session_tmux_refuses() {
    let log = assistant_tmux("", "", "new-session");
    assert_eq!(assistant("/f", "start-2", "claude"), Err("refused".into()));
    assert_eq!(calls(&log).len(), 2);
}

#[test]
fn assistant_ends_a_new_session_whose_claude_cannot_start() {
    for fail in ["source-file", "list-panes", "respawn-pane"] {
        let log = assistant_tmux("", "", fail);
        let err = assistant("/f", "start-2", "claude").unwrap_err();
        assert!(err.contains("refused") || err.contains("has ended"), "{fail}: {err}");
        assert_eq!(calls(&log).last().unwrap(), "kill-session -t =harness-dev-assistant", "{fail}");
        assert!(!calls(&log).contains(&MARK.to_string()));
    }
}

#[test]
fn assistant_reports_a_session_with_no_panes() {
    // Every call prints nothing, so list-panes lists no pane.
    let log = fake(|_| printed(""));
    assert_eq!(assistant("/f", "start-2", "claude"), Err("The tmux session harness-dev-assistant has ended.".into()));
    assert_eq!(calls(&log).last().unwrap(), "kill-session -t =harness-dev-assistant");
}

#[test]
fn assistant_from_an_earlier_start_reports_each_refused_step_and_keeps_the_session() {
    for (fail, err) in [
        ("show-options -qv", "tmux refused the command."),
        ("source-file", "Could not give the session the account: tmux refused the command."),
        ("respawn-pane", "refused"),
        ("set-option", "refused"),
    ] {
        let log = fake(move |line| match line {
            l if l.starts_with(fail) => ran(1, "", if fail == "set-option" || fail == "respawn-pane" { "refused" } else { "" }),
            l if l.starts_with("list-sessions") => printed("harness-dev-assistant"),
            STARTED => printed("start-1"),
            PANES => printed("%3"),
            _ => printed(""),
        });
        let got = assistant("/f", "start-2", "claude");
        // A refused show-options prints nothing, which reads as a session Harness did not start.
        let want = if fail == "show-options -qv" { "A tmux session named harness-dev-assistant, not started by Harness, is in the way. End it, then try again." } else { err };
        assert_eq!(got, Err(want.into()), "{fail}");
        assert!(!calls(&log).iter().any(|c| c.starts_with("kill-session")), "{fail}");
    }
}

#[test]
fn assistant_reports_tmux_missing_when_reading_its_start() {
    let log = fake(|line| match line {
        l if l.starts_with("list-sessions") => printed("harness-dev-assistant"),
        STARTED => Err("`tmux` is not installed or not on the app's PATH.".into()),
        _ => printed(""),
    });
    assert_eq!(assistant("/f", "start-2", "claude"), Err("`tmux` is not installed or not on the app's PATH.".into()));
    assert_eq!(calls(&log).len(), 2);
}
