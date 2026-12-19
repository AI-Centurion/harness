//! Starting and resuming the dev assistant session.

use super::*;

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
            "respawn-pane -k -t %3 /bin/zsh -l -i -c claude --x --continue; exec '/bin/zsh' -l"
                .into(),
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
    assert_eq!(
        calls(&log)[1],
        "new-session -d -s harness-dev-assistant -c /f"
    );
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
        assert!(
            err.contains("refused") || err.contains("has ended"),
            "{fail}: {err}"
        );
        assert_eq!(
            calls(&log).last().unwrap(),
            "kill-session -t =harness-dev-assistant",
            "{fail}"
        );
        assert!(!calls(&log).contains(&MARK.to_string()));
    }
}

#[test]
fn assistant_reports_a_session_with_no_panes() {
    // Every call prints nothing, so list-panes lists no pane.
    let log = fake(|_| printed(""));
    assert_eq!(
        assistant("/f", "start-2", "claude"),
        Err("The tmux session harness-dev-assistant has ended.".into())
    );
    assert_eq!(
        calls(&log).last().unwrap(),
        "kill-session -t =harness-dev-assistant"
    );
}

#[test]
fn assistant_from_an_earlier_start_reports_each_refused_step_and_keeps_the_session() {
    for (fail, err) in [
        ("show-options -qv", "tmux refused the command."),
        (
            "source-file",
            "Could not give the session the account: tmux refused the command.",
        ),
        ("respawn-pane", "refused"),
        ("set-option", "refused"),
    ] {
        let log = fake(move |line| match line {
            l if l.starts_with(fail) => ran(
                1,
                "",
                if fail == "set-option" || fail == "respawn-pane" {
                    "refused"
                } else {
                    ""
                },
            ),
            l if l.starts_with("list-sessions") => printed("harness-dev-assistant"),
            STARTED => printed("start-1"),
            PANES => printed("%3"),
            _ => printed(""),
        });
        let got = assistant("/f", "start-2", "claude");
        // A refused show-options prints nothing, which reads as a session Harness did not start.
        let want = if fail == "show-options -qv" {
            "A tmux session named harness-dev-assistant, not started by Harness, is in the way. End it, then try again."
        } else {
            err
        };
        assert_eq!(got, Err(want.into()), "{fail}");
        assert!(
            !calls(&log).iter().any(|c| c.starts_with("kill-session")),
            "{fail}"
        );
    }
}

#[test]
fn assistant_reports_tmux_missing_when_reading_its_start() {
    let log = fake(|line| match line {
        l if l.starts_with("list-sessions") => printed("harness-dev-assistant"),
        STARTED => Err("`tmux` is not installed or not on the app's PATH.".into()),
        _ => printed(""),
    });
    assert_eq!(
        assistant("/f", "start-2", "claude"),
        Err("`tmux` is not installed or not on the app's PATH.".into())
    );
    assert_eq!(calls(&log).len(), 2);
}
