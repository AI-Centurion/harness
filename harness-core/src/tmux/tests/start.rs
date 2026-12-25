//! Starting an agent in a tmux session of its own.

use super::*;

/// Answers the start's calls: the default shell as /bin/zsh, pane %7, and `fail` (a call's start) refused.
fn start_tmux(fail: &'static str) -> Rc<RefCell<Vec<String>>> {
    fake(move |line| match line {
        l if !fail.is_empty() && l.starts_with(fail) => ran(1, "", "refused"),
        SHELL => printed("/bin/zsh"),
        l if l.starts_with("display-message") => printed("%7"),
        _ => printed(""),
    })
}

#[test]
fn a_worker_starts_in_its_own_session_on_its_account() {
    let log = start_tmux("");
    assert_eq!(start_worker("w", "/f", &Login::main(), "claude --x").as_deref(), Ok("%7"));
    let set = "set-environment -t '=harness-dev-w'";
    assert_eq!(
        calls(&log),
        [
            "new-session -d -s harness-dev-w -c /f".to_string(),
            SHELL.into(),
            format!(
                "source-file - {set} HARNESS_ACCOUNT '@main'\n{set} CLAUDE_CODE_AUTO_COMPACT_WINDOW 250000\n{set} CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS 100000\n{set} CLAUDE_CODE_DISABLE_AUTO_MEMORY 1\nset-environment -r -t '=harness-dev-w' CLAUDE_CODE_OAUTH_TOKEN\n{}",
                no_deepseek("harness-dev-w")
            ),
            "respawn-pane -k -t =harness-dev-w: /bin/zsh -l -i -c claude --x".into(),
            "display-message -p -t =harness-dev-w: #{pane_id}".into(),
        ]
    );
}

#[test]
fn a_worker_tmux_gives_no_session_leaves_nothing_to_end() {
    let log = start_tmux("new-session");
    assert_eq!(start_worker("w", "/f", &Login::main(), "claude"), Err("refused".into()));
    assert_eq!(calls(&log).len(), 1);
}

#[test]
fn a_worker_that_cannot_start_leaves_no_session() {
    for (fail, error) in [
        ("source-file", "Could not give the session the account: tmux refused the command."),
        ("respawn-pane", "refused"),
        ("display-message", "The worker ended as it started."),
    ] {
        let log = start_tmux(fail);
        assert_eq!(start_worker("w", "/f", &Login::main(), "claude"), Err(error.into()), "{fail}");
        assert_eq!(calls(&log).last().unwrap(), "kill-session -t =harness-dev-w", "{fail}");
    }
}

#[test]
fn the_account_is_what_tmux_holds_for_the_session_and_none_when_it_holds_none() {
    let ask = "show-environment -t =w HARNESS_ACCOUNT";
    let log = fake(|_| printed("HARNESS_ACCOUNT=@work\n"));
    assert_eq!(account("w").as_deref(), Some("@work"));
    assert_eq!(calls(&log), [ask]);
    for (answer, why) in [
        (printed("-HARNESS_ACCOUNT\n"), "unset"),
        (printed(""), "nothing printed"),
        (ran(1, "HARNESS_ACCOUNT=@work\n", "unknown variable"), "refused"),
        (Err("`tmux` is not installed or not on the app's PATH.".to_string()), "no tmux"),
    ] {
        let mut answer = Some(answer);
        fake(move |_| answer.take().unwrap());
        assert_eq!(account("w"), None, "{why}");
    }
}
