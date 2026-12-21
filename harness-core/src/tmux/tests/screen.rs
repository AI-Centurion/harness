//! Reading the screen: running commands, prompts, trust and pane commands.

use super::*;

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
fn dialogs_in_lowercase_count_as_prompts() {
    let lines = |s: &str| s.lines().map(|l| l.trim().to_string()).collect::<Vec<_>>();
    let add = "Adding a new directory: ~/harness-harness/projects/demo\n\
        This session hasn't worked here before. Is this a directory you created or one you trust?\n\
        Security guide\n\
        ❯ No, leave it out\n\
        Yes, add it\n\
        enter to confirm · esc to cancel";
    assert!(prompting_lines(&lines(add)));
    assert!(prompting_lines(&lines(&add.replace("enter to confirm · esc to cancel", "esc to exit"))));
    let permission = "Bash command\n  cargo test\n  do you want to proceed?\n  ❯ 1. Yes\n    2. No";
    let (_, choices, selected) = dialog(&lines(permission)).unwrap();
    assert_eq!((choices, selected), (vec!["Yes".to_string(), "No".to_string()], 0));
    let unnumbered = "Fable now runs on usage credits\n\
        ❯ Switch to Sonnet 5.5 and continue\n\
        Continue with usage credits\n\
        enter to confirm · esc to cancel";
    let (text, choices, selected) = dialog(&lines(unnumbered)).unwrap();
    assert_eq!((text.as_str(), choices.len(), selected), ("Fable now runs on usage credits", 2, 0));
}

#[test]
fn the_trust_folder_dialog_counts_as_a_prompt() {
    let screen = "Trust this folder?\n\
        │ /Users/will/harness-harness/projects/0b538ac4/crm\n\
        Files here can run code without asking. Learn more\n\
        ❯ No, exit\n\
        Yes, I trust this folder\n\
        enter to confirm · esc to cancel";
    let lines: Vec<String> = screen.lines().map(|l| l.trim().to_string()).collect();
    assert!(prompting_lines(&lines));
    let (text, choices, selected) = dialog(&lines).unwrap();
    assert!(text.starts_with("Trust this folder?"), "{text}");
    assert_eq!(choices, ["No, exit", "Yes, I trust this folder"]);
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
fn trusting_a_folder_keeps_the_rest_of_the_config() {
    let mut config = serde_json::json!({"numStartups": 3, "projects": {"/w": {"allowedTools": ["Read"]}}});
    assert!(trust(&mut config, "/w"));
    assert_eq!(config, serde_json::json!({"numStartups": 3, "projects": {"/w": {"allowedTools": ["Read"], "hasTrustDialogAccepted": true}}}));
    assert!(!trust(&mut config, "/w"));
    assert!(trust(&mut config, "/c"));
    assert_eq!(config["projects"]["/c"], serde_json::json!({"hasTrustDialogAccepted": true}));
    let mut empty = serde_json::json!({});
    assert!(trust(&mut empty, "/w"));
    assert_eq!(empty, serde_json::json!({"projects": {"/w": {"hasTrustDialogAccepted": true}}}));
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
